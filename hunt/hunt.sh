# The merged tree with the look for a release where it was, beside the build that looks last.
set -uo pipefail
export MAKASE_LLAMA_SRC="$PWD/vendor/llama.cpp"; mkdir -p v; cp "$NEW" v/last
git apply -R hunt/look-last.patch && cargo build --release --locked --features llama 2>&1 | tail -1; cp target/release/makase v/all; git apply hunt/look-last.patch
export ALL="$PWD/v/all" LAST="$PWD/v/last"; sha256sum v/*; python3 -u hunt/host.py
