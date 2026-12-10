#!/usr/bin/env bash
# Uploads hf/stage to Hugging Face. It refuses to run as any account but the
# one named here, so a stale login cannot publish the model to the wrong place.
#
#   hf auth login          # as thecsguy
#   ./hf/upload.sh
set -euo pipefail
ACCOUNT="${HF_ACCOUNT:-thecsguy}"
REPO="${HF_REPO:-$ACCOUNT/makase-GGUF}"
STAGE="$(cd "$(dirname "$0")" && pwd)/stage"

who="$(hf auth whoami 2>/dev/null | sed 's/\x1b\[[0-9;]*m//g' | awk '/^user:/ {print $2}')"
if [ "$who" != "$ACCOUNT" ]; then
  echo "Logged in to Hugging Face as '${who:-nobody}', not '$ACCOUNT'. Run: hf auth login" >&2
  exit 1
fi
for file in README.md LICENSE; do
  [ -f "$STAGE/$file" ] || { echo "missing $STAGE/$file" >&2; exit 1; }
done
ls "$STAGE"/*.gguf >/dev/null 2>&1 || { echo "no .gguf in $STAGE" >&2; exit 1; }

echo "Uploading to $REPO:"
ls -lh "$STAGE"
hf upload "$REPO" "$STAGE" . --repo-type model --commit-message "Makase model"
echo "https://huggingface.co/$REPO"
