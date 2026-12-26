// What stands in front of ggml's own code. See kernels.cpp.
#pragma once

#include "ggml-cpu-impl.h"

// Does the attention `dst` asks for and says so, or leaves it to ggml.
// `is_wide` says the processor takes AVX-512.
bool mk_attention(const ggml_compute_params *params, ggml_tensor *dst, bool is_wide);
// The part of it for 64 new tokens or more.
void mk_attention_many(const ggml_compute_params *params, ggml_tensor *dst, bool is_wide);

extern "C" {
// Picks a kernel by name for what comes next, or the best one without. Says
// no and leaves the work to ggml when the name is none, such as "off", or when
// this processor cannot run it. Not while a model runs.
bool mk_use_kernel(const char *name);
// The kernel that has done the work so far, or "ggml".
const char *mk_kernel();
}
