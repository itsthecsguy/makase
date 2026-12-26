// The C++ between Makase and llama.cpp. It wraps the handful of calls the binary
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
#include <ctime>
#include <string>
#include <sys/time.h>
#include <unistd.h>
#include <utility>
#include <vector>

extern "C" {

// From src/threads.rs: whether other programs took CPU time from a step that
// has run for `wall` microseconds and used `cpu` of them on all its threads.
bool makase_is_crowded(int64_t wall, int64_t cpu, int32_t threads);

struct mk_model {
    llama_model *model;
    const llama_vocab *vocab;
    int32_t n_ctx_min;
    int32_t n_threads;
    // Whether a step that takes far too long lowers the number of threads.
    bool may_drop;
    // When the step that is running has taken too long, or 0 for never.
    int64_t deadline;
    // When that step was last looked at, or began, and how much CPU time the
    // process had used by then.
    int64_t step_wall;
    int64_t step_cpu;
    // Whether the step was found to be late on a crowded machine.
    bool late;
    // Tells whether the request that runs is out of date, or null while there
    // is no telling. Then when it was last asked, and whether it said yes.
    bool (*newer)(void *);
    void *newer_data;
    int64_t looked;
    bool stale;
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
    // What the context holds after the fixed part: the request before this
    // one, up to where the reply began.
    std::vector<llama_token> held;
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
    int32_t threads;
    // How often the model ran for the reply, and how many tokens of the
    // request were still there from the one before.
    int32_t steps;
    int32_t kept_tokens;
    // How likely the model held the token it was least sure of, from 0 to 1.
    double sureness;
};

}  // extern "C"

// For measuring only.
static void trace(const char *what, int64_t since, int32_t n) {
    static const bool on = getenv("MAKASE_TRACE") != nullptr;
    if (on) {
        fprintf(stderr, "%s %d tokens %.1f ms\n", what, n, (llama_time_us() - since) / 1000.0);
    }
}

static bool is_rough() {
    static const bool on = getenv("MAKASE_ROUGH") != nullptr;
    return on;
}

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

// Whether the typing has moved past the request that runs. Asking reads a
// pipe, so it is asked no more than twice in a millisecond.
static bool is_stale(mk_model *m) {
    if (m->stale || m->newer == nullptr) {
        return m->stale;
    }
    const int64_t now = llama_time_us();
    if (now - m->looked >= 500) {
        m->looked = now;
        m->stale = m->newer(m->newer_data);
    }
    return m->stale;
}

static int64_t cpu_time_us() {
    timespec t;
    clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &t);
    return (int64_t) t.tv_sec * 1000000 + t.tv_nsec / 1000;
}

// How long a slow step goes on before it is looked at again.
static const int64_t NEXT_LOOK = 100000;

// Past its limit a step is on a crowded machine or on a slow one. On a slow one
// a single thread would only take longer, so there the step goes on.
static bool is_late(mk_model *m) {
    if (m->late || m->deadline == 0) {
        return m->late;
    }
    const int64_t now = llama_time_us();
    if (now <= m->deadline) {
        return false;
    }
    const int64_t cpu = cpu_time_us();
    m->late = makase_is_crowded(now - m->step_wall, cpu - m->step_cpu, m->n_threads);
    m->step_wall = now;
    m->step_cpu = cpu;
    m->deadline = now + NEXT_LOOK;
    return m->late;
}

// llama.cpp asks this after every operation of a step.
static bool give_up(void *data) {
    mk_model *m = (mk_model *) data;
    return is_stale(m) || is_late(m);
}

// Threads that wait for each other on a machine with no CPU to spare take
// seconds for a step that takes a few milliseconds. One thread waits for
// nobody. So a step on several threads gets a limit. One that goes over it
// while other programs take CPU time from the threads is stopped and done again
// on one thread, which has no limit. A slow machine goes over it too, and keeps
// its threads.
//
// A token looks at every one before it, and far into a long list that is most
// of the work. One thread of an M1 takes 1.3 us for each of them in a batch
// and 8 us in a step of fewer than 64 tokens, which llama.cpp reads in
// another way. The limit allows four times that. Within the smallest context
// it is little, and the numbers above cover it.
static int64_t step_limit(const mk_model *m, int32_t count, llama_pos pos) {
    const int64_t far = std::max(0, pos - m->n_ctx_min);
    return 80000 + (4000 + far * (count < 64 ? 32 : 5)) * count;
}

static int32_t run_step(mk_model *m, int32_t count, llama_pos pos) {
    const bool limited = m->may_drop && m->n_threads > 1;
    m->late = false;
    m->step_wall = llama_time_us();
    m->step_cpu = cpu_time_us();
    m->deadline = limited ? m->step_wall + step_limit(m, count, pos) : 0;
    int32_t status = llama_process(m->ctx, LLAMA_PROCESS_TYPE_DECODE, m->batch);
    const bool late = is_late(m);
    m->deadline = 0;
    m->late = false;
    if (late) {
        m->n_threads = 1;
        llama_set_n_threads(m->ctx, 1, 1);
    }
    // 2 says it was stopped, and its tokens are out of the memory again.
    if (late && status == 2 && !m->stale) {
        status = llama_process(m->ctx, LLAMA_PROCESS_TYPE_DECODE, m->batch);
    }
    return status;
}

// Evaluates `n` tokens that start at position `pos_0`, a batch at a time. The
// last `n_out` tokens of the last batch get logits.
static int32_t process(mk_model *m, const llama_token *tokens, int32_t n, llama_pos pos_0, int32_t n_out = 1) {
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
        for (int32_t i = std::max(0, count - n_out); i < count; ++i) {
            llama_batch_ext_set_output_logits(m->batch, i, true);
        }
        const int32_t status = run_step(m, count, pos_0 + done);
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
    m->held.clear();
}

// Largest context a request can ask for. The model of 0.4 was made for no
// more, and a longer prompt is refused.
static const int32_t CONTEXT_MAX = 8192;
// Longest fixed part. A context of 4,096 tokens was the largest before, so
// every list that got an answer then is still shown whole. The other half has
// room for any request in any script.
static const int32_t PREFIX_MAX = 4096;
static const int32_t BATCH = 256;
// The room left for a request and its reply when only the fixed part is read.
// Without it the first request after a long list often made the context again.
static const int32_t REQUEST_ROOM = 160;
// How much of a long fixed part is read between two saves of its state.
static const int32_t SAVE_EVERY = 4 * BATCH;

static int32_t context_limit(const mk_model *m) {
    const int32_t made_for = llama_model_n_ctx_train(m->model);
    return made_for > 0 && made_for < CONTEXT_MAX ? made_for : CONTEXT_MAX;
}

// Makes sure the context has room for `needed` tokens. The memory for past
// tokens is sized by the context, so it is kept as small as the prompt
// allows: 512 tokens hold the usual prompt, the longest request in English
// and a full reply. A machine with very many themes, or a request in a
// script that takes several tokens a letter, gets a larger one.
static bool room_for(mk_model *m, int32_t needed) {
    if (m->ctx != nullptr && (uint32_t) needed <= llama_n_ctx(m->ctx)) {
        return true;
    }
    const int32_t limit = context_limit(m);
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
    if (is_rough()) {
        cp.n_seq_max = 2;
        cp.kv_unified = true;
    }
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
    // The memory of LFM2.5 cannot give back half a step, so there a slow one
    // runs to its end and only the next ones are on one thread.
    if (!llama_model_is_recurrent(m->model) && !llama_model_is_hybrid(m->model)) {
        llama_set_abort_callback(m->ctx, give_up, m);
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

// llama.cpp rounds a little differently when it reads several tokens in one
// run. Over 5,700 tokens that moved the distance between the first two
// choices by 0.03 in the middle and 0.7 at most. Two choices closer than this
// count as a tie, which only reading one token at a time may settle.
static const float TIE = 1.0f;

// The likeliest entry the grammar left standing, or -1 if it struck them all.
// `lead` is how far it is ahead of the next one.
static llama_token allowed(llama_sampler *grammar, llama_token_data *data, size_t n, float *lead) {
    llama_token_data_array some = {data, n, -1, false};
    llama_sampler_apply(grammar, &some);
    const llama_token_data *top = nullptr;
    const llama_token_data *next = nullptr;
    for (size_t i = 0; i < some.size; ++i) {
        const llama_token_data *one = &some.data[i];
        if (std::isinf(one->logit)) {
            continue;
        }
        if (top == nullptr || likelier(*one, *top)) {
            next = top;
            top = one;
        } else if (next == nullptr || likelier(*one, *next)) {
            next = one;
        }
    }
    *lead = top == nullptr || next == nullptr ? INFINITY : top->logit - next->logit;
    return top == nullptr ? -1 : top->id;
}

// How likely the model held `choice`, out of every token there is. The grammar
// has no part in this. A model that wanted to write something the grammar
// forbids was made to say something else, and that counts as doubt.
static double share_of(const float *logits, int32_t n_vocab, llama_token choice) {
    double all = 0.0;
    for (llama_token id = 0; id < n_vocab; ++id) {
        all += std::exp((double) logits[id] - (double) logits[choice]);
    }
    return 1.0 / all;
}

// The next token of the reply. `tie`, if given, tells whether another choice
// the grammar allows was as good as this one.
static llama_token pick(llama_sampler *grammar, const float *logits, int32_t n_vocab, std::vector<llama_token_data> &all, bool *tie) {
    llama_token best = 0;
    for (llama_token id = 1; id < n_vocab; ++id) {
        if (logits[id] > logits[best]) {
            best = id;
        }
    }
    if (tie != nullptr) {
        all.clear();
        for (llama_token id = 0; id < n_vocab; ++id) {
            if (logits[best] - logits[id] < TIE && id != best) {
                all.push_back({id, logits[id], 0.0f});
            }
        }
        *tie = !all.empty();
    }
    if (grammar == nullptr) {
        return best;
    }
    float lead = INFINITY;
    llama_token_data one = {best, logits[best], 0.0f};
    llama_token choice = allowed(grammar, &one, 1, &lead);
    if (choice >= 0) {
        if (tie != nullptr && *tie) {
            *tie = allowed(grammar, all.data(), all.size(), &lead) >= 0;
        }
    } else {
        all.resize(n_vocab);
        for (llama_token id = 0; id < n_vocab; ++id) {
            all[id] = {id, logits[id], 0.0f};
        }
        const size_t few = (size_t) std::min(SHORTLIST, n_vocab);
        std::partial_sort(all.begin(), all.begin() + few, all.end(), likelier);
        choice = allowed(grammar, all.data(), few, &lead);
        if (choice < 0 && few < all.size()) {
            choice = allowed(grammar, all.data() + few, all.size() - few, &lead);
        }
        if (choice < 0) {
            // Nothing fits, which a grammar with an end never says. End the reply.
            return -1;
        }
        if (tie != nullptr) {
            *tie = lead < TIE;
        }
    }
    llama_sampler_accept(grammar, choice);
    return choice;
}

// Replies that would fit the request, one per line and the likeliest first. An
// empty line parts the guesses for one change from those for the next.
// Nothing in them is ever taken on trust. The model reads the rest of one
// together with the tokens it has to read anyway, and says at each place what
// it would have written there. As long as that is the same, one run of the
// model gives several tokens of the reply.
struct mk_drafts {
    std::vector<std::vector<std::string>> groups;
    // How many lines of the reply are written.
    size_t n_done = 0;
    // The line of the reply that is being written.
    std::string line;
    std::vector<llama_token> tokens;
    bool lost = false;

    explicit mk_drafts(const char *text) {
        while (text != nullptr && *text != '\0') {
            const char *end = strchr(text, '\n');
            const size_t len = end == nullptr ? strlen(text) : (size_t) (end - text);
            if (len == 0 || groups.empty()) {
                groups.emplace_back();
            }
            if (len > 0) {
                groups.back().emplace_back(text, len);
            }
            text += len + (end == nullptr ? 0 : 1);
        }
    }

    void wrote(llama_token token, const std::string &piece) {
        const size_t cut = piece.rfind('\n');
        if (cut == std::string::npos) {
            line += piece;
            tokens.push_back(token);
            return;
        }
        // One reply does not say the same twice.
        const std::string done = line + piece.substr(0, piece.find('\n'));
        for (auto &lines : groups) {
            lines.erase(std::remove(lines.begin(), lines.end(), done), lines.end());
        }
        ++n_done;
        // A token that ends a line and starts the next cannot be matched.
        line = piece.substr(cut + 1);
        tokens.clear();
        lost = !line.empty();
    }

    // The rest of the likeliest line that starts with what is there already.
    std::vector<llama_token> rest(const llama_vocab *vocab, int32_t most) const {
        std::vector<llama_token> all;
        if (lost || most <= 0) {
            return all;
        }
        // The guesses for this change come first, then those for the others.
        for (size_t i = 0; i < groups.size(); ++i) {
            for (const std::string &one : groups[(n_done + i) % groups.size()]) {
                if (one.size() <= line.size() || one.compare(0, line.size(), line) != 0) {
                    continue;
                }
                all.clear();
                if (tokenize(vocab, one.c_str(), false, all) && all.size() > tokens.size() && std::equal(tokens.begin(), tokens.end(), all.begin())) {
                    all.erase(all.begin(), all.begin() + tokens.size());
                    all.resize(std::min(all.size(), (size_t) most));
                    return all;
                }
            }
        }
        all.clear();
        return all;
    }
};

// How much of a guess is read at once: a little at first, and twice as much
// each time all of it was right. A token read for nothing costs about a
// quarter of what a run of the model does.
static const int32_t DRAFT_FIRST = 2;
static const int32_t DRAFT_MAX = 16;

extern "C" {

// `n_ctx` is the smallest context to make. `kv_q8` keeps the memory for past
// tokens in one byte a number.
mk_model *mk_load(const char *path, int32_t n_ctx, int32_t kv_q8, char *err, size_t err_cap) {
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
    m->n_threads = 1;
    m->may_drop = false;
    m->deadline = 0;
    m->late = false;
    m->newer = nullptr;
    m->newer_data = nullptr;
    m->looked = 0;
    m->stale = false;
    m->kv_q8 = kv_q8 != 0;
    m->ctx = nullptr;
    m->batch = nullptr;
    m->trims = !llama_model_is_recurrent(m->model) && !llama_model_is_hybrid(m->model);
    return m;
}

// How many threads the next request runs on. With `may_drop` a step that
// takes far too long ends that, and the rest of the request runs on one.
void mk_set_threads(mk_model *m, int32_t n_threads, int32_t may_drop) {
    m->n_threads = std::max(1, n_threads);
    m->may_drop = may_drop != 0;
    if (m->ctx != nullptr) {
        llama_set_n_threads(m->ctx, m->n_threads, m->n_threads);
    }
}

// From now on a request stops once `newer` says yes. Null ends that.
void mk_stop_when(mk_model *m, bool (*newer)(void *), void *data) {
    m->newer = newer;
    m->newer_data = data;
    m->looked = 0;
    m->stale = false;
}

int32_t mk_is_stale(mk_model *m) {
    return is_stale(m) ? 1 : 0;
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

// 1 when `prefix` is short enough to be shown to the model whole.
int32_t mk_fits(mk_model *m, const char *prefix) {
    const size_t room = (size_t) std::min(PREFIX_MAX, context_limit(m) - m->n_ctx_min);
    // No token is shorter than a byte. Most prompts need no counting.
    if (strlen(prefix) <= room) {
        return 1;
    }
    std::vector<llama_token> ids;
    return tokenize(m->vocab, prefix, true, ids) && ids.size() <= room ? 1 : 0;
}

// The longest a step may take on several threads, in microseconds. A test
// holds it against what a step takes.
int64_t mk_step_limit(mk_model *m, int32_t count, int32_t pos) {
    return step_limit(m, count, pos);
}

// The tokens a state file says it holds, or none if it is not one. They come
// first in the file, after two numbers that name its format and their count.
static std::vector<llama_token> saved_tokens(const mk_model *m, const char *path) {
    std::vector<llama_token> tokens;
    FILE *file = fopen(path, "rb");
    if (file == nullptr) {
        return tokens;
    }
    uint32_t start[3];
    if (fread(start, sizeof(uint32_t), 3, file) == 3 && start[0] == LLAMA_SESSION_MAGIC && start[1] == LLAMA_SESSION_VERSION &&
        start[2] <= (uint32_t) context_limit(m)) {
        tokens.resize(start[2]);
        if (fread(tokens.data(), sizeof(llama_token), tokens.size(), file) != tokens.size()) {
            tokens.clear();
        }
    }
    fclose(file);
    return tokens;
}

// 1 when the state file holds all of `prefix`.
int32_t mk_is_saved(mk_model *m, const char *prefix, const char *state_path) {
    std::vector<llama_token> head;
    return tokenize(m->vocab, prefix, true, head) && saved_tokens(m, state_path) == head ? 1 : 0;
}

// How much of a saved state is of use for `head`. When a font has come or
// gone, that is the whole batches before it. The rest is then read in the same
// batches as in a full read, so the numbers are the same too.
static int32_t same_start(const mk_model *m, const std::vector<llama_token> &head, const std::vector<llama_token> &saved) {
    if (saved == head) {
        return (int32_t) head.size();
    }
    const auto same = std::mismatch(head.begin(), head.end(), saved.begin(), saved.end()).first - head.begin();
    return m->trims ? (int32_t) same / BATCH * BATCH : 0;
}

// Loads what the state file has of `head` into an empty context, and returns
// how many tokens that is.
static int32_t restore(mk_model *m, const char *path, const std::vector<llama_token> &head) {
    if (same_start(m, head, saved_tokens(m, path)) == 0) {
        return 0;
    }
    llama_memory_t memory = llama_get_memory(m->ctx);
    std::vector<llama_token> saved(llama_n_ctx(m->ctx));
    size_t n_saved = 0;
    if (llama_state_load_file(m->ctx, path, saved.data(), saved.size(), &n_saved)) {
        saved.resize(n_saved);
        const int32_t same = same_start(m, head, saved);
        if (saved == head || (same > 0 && llama_memory_seq_rm(memory, 0, same, -1))) {
            return same;
        }
    }
    llama_memory_clear(memory, true);
    return 0;
}

// Prototype. The context holds all of `old`. When `head` differs from it in one
// place, only that is read, and what comes after it is moved to its new place.
// Those tokens never saw the new name, so this is close to a full read and not
// the same.
static bool mend(mk_model *m, const std::vector<llama_token> &head, const std::vector<llama_token> &old) {
    const size_t least = std::min(head.size(), old.size());
    size_t before = 0, after = 0;
    while (before < least && head[before] == old[before]) {
        ++before;
    }
    while (after < least - before && head[head.size() - 1 - after] == old[old.size() - 1 - after]) {
        ++after;
    }
    const llama_pos gone = (llama_pos) (old.size() - before - after), fresh = (llama_pos) (head.size() - before - after), at = (llama_pos) before;
    llama_memory_t memory = llama_get_memory(m->ctx);
    if (after == 0 || fresh > 200) {
        return false;
    }
    const int64_t t0 = llama_time_us();
    llama_memory_seq_cp(memory, 0, 1, at + gone, -1);
    llama_memory_seq_rm(memory, 0, at, -1);
    if (fresh != gone) {
        llama_memory_seq_add(memory, 1, at + gone, -1, fresh - gone);
    }
    if (fresh > 0 && process(m, head.data() + before, fresh, at) != 0) {
        llama_memory_clear(memory, true);
        return false;
    }
    llama_memory_seq_cp(memory, 1, 0, -1, -1);
    llama_memory_seq_rm(memory, 1, -1, -1);
    trace("mend", t0, fresh);
    return true;
}

// Saves the state after the first `n` tokens of `head`, which are all the
// context holds.
static void save(mk_model *m, const char *path, const std::vector<llama_token> &head, int32_t n) {
    // Written beside the target and renamed, so a crash never leaves half a
    // file. The name is this process's own: the service at login and a
    // request can both get here at once.
    const std::string tmp = std::string(path) + "." + std::to_string((long) getpid()) + ".tmp";
    if (!llama_state_save_file(m->ctx, tmp.c_str(), head.data(), (size_t) n)) {
        remove(tmp.c_str());
        return;
    }
    if (n < (int32_t) head.size()) {
        // The background service leaves a new state alone. This one still
        // needs it, so it is given an old date.
        const timeval old[2] = {{0, 0}, {0, 0}};
        utimes(tmp.c_str(), old);
    }
    if (rename(tmp.c_str(), path) != 0) {
        remove(tmp.c_str());
    }
}

// Runs `prefix + request + suffix` and writes the reply into `out`.
//
// `prefix` is the part that is the same for every request on this machine.
// Its evaluated state is kept in this process and in `state_path`, so later
// calls skip it. With `max_tokens` 0 and no request, only the prefix is read.
// `drafts` holds guesses at the reply, see `mk_drafts`. Without it the request
// is read whole and the reply is written one token at a time.
// Returns the reply length, -1 with a message in `err`, or -2 when the request
// was stopped. A stopped one leaves the fixed part and as much of the request
// as was read, which is what the next one finds after any other. One that was
// only to read the prefix leaves what it read in the file.
int32_t mk_generate(mk_model *m, const char *prefix, const char *request, const char *suffix, const char *grammar,
                    const char *drafts, const char *state_path, int32_t max_tokens, char *out, size_t out_cap,
                    mk_timing *timing, char *err, size_t err_cap) {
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
    const int32_t needed = n_head + n_tail + max_tokens;
    const bool keeps_file = state_path != nullptr && state_path[0] != '\0';
    int32_t room = only_prefix ? std::max(needed, std::min(needed + REQUEST_ROOM, context_limit(m))) : needed;
    if (is_rough()) {
        room = std::max(room, std::min(needed + REQUEST_ROOM, context_limit(m)));
    }
    if (keeps_file && m->pinned_head != head) {
        // A state is loaded whole before its end is cut off. The one from
        // before some fonts were removed is longer than this prompt.
        const std::vector<llama_token> saved = saved_tokens(m, state_path);
        if (same_start(m, head, saved) > 0 || is_rough()) {
            room = std::max(room, (int32_t) saved.size());
        }
    }
    if (!room_for(m, room)) {
        fail(err, err_cap, m->ctx == nullptr && needed <= context_limit(m) ? "could not start the model" : "the request is too long");
        return -1;
    }

    llama_memory_t memory = llama_get_memory(m->ctx);
    const int64_t t_start = llama_time_us();

    // The prefix may still be in this context from the request before.
    bool cached = false;
    // While somebody types, each request starts the way the last one did. The
    // last token is read again in any case, for what it says comes next.
    int32_t n_kept = 0;
    if (m->pinned_head == head) {
        while (drafts != nullptr && n_kept + 1 < n_tail && n_kept < (int32_t) m->held.size() && m->held[n_kept] == tail[n_kept]) {
            ++n_kept;
        }
        // Drop what came after it. Memory that keeps its state per token can.
        if (m->trims && llama_memory_seq_rm(memory, 0, (llama_pos) (n_head + n_kept), -1)) {
            cached = true;
        } else {
            n_kept = 0;
            m->trims = false;
            cached = !m->pinned_state.empty() &&
                     llama_state_set_data(m->ctx, m->pinned_state.data(), m->pinned_state.size()) == m->pinned_state.size();
        }
    }
    m->held.clear();
    if (is_rough() && !cached) {
        if (m->pinned_head.empty() && keeps_file) {
            std::vector<llama_token> saved(llama_n_ctx(m->ctx));
            size_t n_saved = 0;
            llama_memory_clear(memory, true);
            if (llama_state_load_file(m->ctx, state_path, saved.data(), saved.size(), &n_saved)) {
                saved.resize(n_saved);
                trace("load all", t_start, (int32_t) n_saved);
                cached = saved == head || mend(m, head, saved);
            }
        } else if (!m->pinned_head.empty()) {
            cached = llama_memory_seq_rm(memory, 0, (llama_pos) m->pinned_head.size(), -1) && mend(m, head, m->pinned_head);
        }
    }
    if (!cached) {
        n_kept = 0;
        m->pinned_head.clear();
        m->pinned_state.clear();
        llama_memory_clear(memory, true);
    }

    const int32_t n_cached = cached ? n_head : keeps_file ? restore(m, state_path, head) : 0;
    if (!cached) {
        trace("load", t_start, n_cached);
    }
    // A long list takes a slow machine a minute. The state is saved on the
    // way, so a text box that is closed in that time has not read for nothing.
    // The next request needs this part too, so nothing stops it. The background
    // service reads nothing else, and does stop for a request.
    const auto newer = only_prefix ? m->newer : std::exchange(m->newer, nullptr);
    for (int32_t at = n_cached; at < n_head;) {
        const int32_t count = m->trims ? std::min(SAVE_EVERY, n_head - at) : n_head - at;
        const int64_t t_read = llama_time_us();
        const int32_t status = process(m, head.data() + at, count, at);
        trace("read", t_read, count);
        if (status != 0) {
            m->newer = newer;
            const bool stopped = status == 2 && m->stale;
            // The batches that were done by then.
            const int32_t done = (int32_t) llama_memory_seq_pos_max(memory, 0) + 1;
            if (stopped && keeps_file && done > at) {
                save(m, state_path, head, done);
            }
            llama_memory_clear(memory, true);
            if (stopped) {
                return -2;
            }
            fail(err, err_cap, "the model failed on the prompt");
            return -1;
        }
        at += count;
        if (keeps_file) {
            const int64_t t_save = llama_time_us();
            save(m, state_path, head, at);
            trace("save", t_save, at);
        }
    }
    m->newer = newer;
    m->pinned_head = head;
    if (!m->trims && m->pinned_state.empty()) {
        m->pinned_state.resize(llama_state_get_size(m->ctx));
        m->pinned_state.resize(llama_state_get_data(m->ctx, m->pinned_state.data(), m->pinned_state.size()));
    }
    if (only_prefix) {
        if (timing != nullptr) {
            timing->prompt_tokens = n_head;
            timing->cached_tokens = n_cached;
            timing->output_tokens = 0;
            timing->ended = 0;
            timing->prompt_ms = (llama_time_us() - t_start) / 1000.0;
            timing->decode_ms = 0.0;
            timing->threads = m->n_threads;
            timing->steps = 0;
            timing->kept_tokens = 0;
            timing->sureness = 1.0;
        }
        return 0;
    }

    const int32_t n_vocab = llama_vocab_n_tokens(m->vocab);
    const int32_t n_batch = (int32_t) llama_n_batch(m->ctx);
    std::string reply;
    int32_t n_out = 0;
    int32_t n_steps = 0;
    int64_t t_prompt = 0;
    double sureness = 1.0;
    bool ended = false;
    llama_sampler *rules = nullptr;
    // The reply is written with guesses first. If two choices were as good as
    // each other at some place, it is written again from the start, reading
    // the way it would without them, so it comes out the same either way.
    for (bool plain = false;; plain = true) {
        if (plain) {
            if (!llama_memory_seq_rm(memory, 0, n_head, -1)) {
                m->pinned_head.clear();
                llama_sampler_free(rules);
                fail(err, err_cap, "the model could not start over");
                return -1;
            }
            n_kept = 0;
            n_out = 0;
            sureness = 1.0;
            reply.clear();
            llama_sampler_free(rules);
            rules = nullptr;
        }
        // A guess has to be taken back when it is wrong, which needs a memory
        // that can drop its last tokens.
        mk_drafts guesses(m->trims && !plain ? drafts : nullptr);
        int32_t most = DRAFT_FIRST;
        const auto guess = [&](int32_t written, int32_t beside) {
            return guesses.rest(m->vocab, std::min({most, max_tokens - written - 1, n_batch - beside}));
        };
        std::vector<llama_token> draft = guess(0, n_tail - n_kept);
        std::vector<llama_token> step(tail.begin() + n_kept, tail.end());
        step.insert(step.end(), draft.begin(), draft.end());
        ++n_steps;
        const int32_t status = process(m, step.data(), (int32_t) step.size(), n_head + n_kept, (int32_t) draft.size() + 1);
        if (status == 2 && m->stale) {
            m->held.assign(tail.begin(), tail.begin() + n_kept);
            llama_sampler_free(rules);
            return -2;
        }
        if (status != 0) {
            m->pinned_head.clear();
            llama_sampler_free(rules);
            fail(err, err_cap, "the model failed on the request");
            return -1;
        }
        if (t_prompt == 0) {
            t_prompt = llama_time_us();
        }
        if (grammar != nullptr && grammar[0] != '\0') {
            rules = llama_sampler_init_grammar(m->vocab, grammar, "root");
            if (rules == nullptr) {
                fail(err, err_cap, "the grammar did not parse");
                return -1;
            }
        }

        // Everything before this place is in the context and right.
        llama_pos pos = n_head + n_tail;
        // How much of the draft the model has agreed with.
        size_t agreed = 0;
        // Whether anything was read in another way than one token at a time.
        bool differs = n_kept > 0 || !draft.empty();
        bool tie = false;
        while (n_out < max_tokens) {
            const float *logits = llama_get_logits_ith(m->ctx, (int32_t) agreed - (int32_t) draft.size() - 1);
            if (logits == nullptr) {
                break;
            }
            const llama_token token = pick(rules, logits, n_vocab, m->scratch, differs ? &tie : nullptr);
            if (token < 0 || tie) {
                break;
            }
            sureness = std::min(sureness, share_of(logits, n_vocab, token));
            // Under a grammar the end mark can only be picked once a whole
            // reply is written.
            if (llama_vocab_is_eog(m->vocab, token)) {
                ended = true;
                break;
            }
            char piece[256];
            const int32_t n = llama_token_to_piece(m->vocab, token, piece, sizeof(piece), 0, false);
            if (n > 0) {
                reply.append(piece, n);
            }
            guesses.wrote(token, std::string(piece, (size_t) std::max(n, 0)));
            ++n_out;
            if (agreed < draft.size() && draft[agreed] == token) {
                ++agreed;
                ++pos;
                continue;
            }
            if (agreed < draft.size() && !llama_memory_seq_rm(memory, 0, pos, -1)) {
                break;
            }
            most = agreed > 0 && agreed == draft.size() ? std::min(2 * most, DRAFT_MAX) : DRAFT_FIRST;
            draft = guess(n_out, 1);
            differs = differs || !draft.empty();
            agreed = 0;
            step.assign(1, token);
            step.insert(step.end(), draft.begin(), draft.end());
            ++n_steps;
            if (is_stale(m) || process(m, step.data(), (int32_t) step.size(), pos++, (int32_t) step.size()) != 0) {
                break;
            }
        }
        if (!tie) {
            break;
        }
    }
    m->held = tail;
    const int64_t t_end = llama_time_us();
    llama_sampler_free(rules);
    if (m->stale) {
        return -2;
    }

    if (timing != nullptr) {
        timing->prompt_tokens = n_head + n_tail;
        timing->cached_tokens = n_cached;
        timing->output_tokens = n_out;
        timing->ended = ended ? 1 : 0;
        timing->prompt_ms = (t_prompt - t_start) / 1000.0;
        timing->decode_ms = (t_end - t_prompt) / 1000.0;
        timing->threads = m->n_threads;
        timing->steps = n_steps;
        timing->kept_tokens = n_kept;
        timing->sureness = sureness;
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
