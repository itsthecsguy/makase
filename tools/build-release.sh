#!/usr/bin/env bash
# Builds the release binary the way every release is built: llama.cpp at the
# commit in llama.commit, CPU only, C++ runtime linked in. The instruction
# set is AVX2 on x86-64 and plain ARMv8-A on aarch64. Writes the binary for
# the machine it runs on, dist/makase-x86_64-linux or dist/makase-aarch64-linux,
# and its .sha256 file.
set -euo pipefail
cd "$(dirname "$0")/.."

commit="$(cat llama.commit)"
if [ "$(git -C vendor/llama.cpp rev-parse HEAD 2>/dev/null || true)" != "$commit" ]; then
  rm -rf vendor/llama.cpp && mkdir -p vendor/llama.cpp
  git -C vendor/llama.cpp init -q
  git -C vendor/llama.cpp fetch -q --depth 1 https://github.com/ggml-org/llama.cpp.git "$commit"
  git -C vendor/llama.cpp checkout -q FETCH_HEAD
fi

cargo build --release --locked --features llama
# Our own code for the model's sums has to round as this llama.cpp does. The
# output names the kernels this processor cannot run, which are not checked.
cargo test --release --locked --features llama --test kernels -- --nocapture

name="makase-$(uname -m)-linux"
mkdir -p dist
install -m 755 target/release/makase "dist/$name"
(cd dist && sha256sum "$name" > "$name.sha256")

# The binary must start on any current Arch install, so it may not need a
# newer glibc than the one named here.
limit="${MAKASE_MAX_GLIBC:-2.39}"
needs="$(objdump -T "dist/$name" | grep -o 'GLIBC_[0-9.]*' | sed 's/GLIBC_//' | sort -V | tail -n 1)"
if [ "$(printf '%s\n%s\n' "$needs" "$limit" | sort -V | tail -n 1)" != "$limit" ]; then
  echo "dist/$name needs glibc $needs, above the limit of $limit" >&2
  exit 1
fi

"dist/$name" --version
echo "glibc $needs or newer"
cat "dist/$name.sha256"
