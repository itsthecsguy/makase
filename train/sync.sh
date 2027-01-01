#!/usr/bin/env bash
# Copies this checkout to the training box and builds the model-enabled binary there.
set -euo pipefail
cd "$(dirname "$0")/.."
BOX="${MAKASE_BOX:-loopy-5090}"
tmp="$(mktemp "${TMPDIR:-/tmp}/makase-src.XXXXXX")"
COPYFILE_DISABLE=1 tar --no-xattrs -czf "$tmp" --exclude target --exclude .git --exclude vendor --exclude dist --exclude media --exclude '*.gguf' .
instabox push "$BOX" "$tmp" /data/workspace/makase-src.tgz >/dev/null
rm -f "$tmp"
# shellcheck disable=SC2016
instabox exec "$BOX" --timeout 600 -- bash -lc '
  set -eo pipefail
  mkdir -p /data/workspace/makase && cd /data/workspace/makase && tar -xzf ../makase-src.tgz
  export CARGO_TARGET_DIR=/data/workspace/makase-target
  export MAKASE_LLAMA_SRC=$HOME/llama.cpp MAKASE_LLAMA_BUILD=/data/workspace/makase-train/llama-cpu
  # grep finds nothing in some builds that work, and must not hide one that fails.
  cargo build --release --features llama 2>&1 | { grep -E "^(warning|error)|Finished|-->" || true; }
  ls -la $CARGO_TARGET_DIR/release/makase
' 2>&1 | grep -v "^instabox"
