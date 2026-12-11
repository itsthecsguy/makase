#!/usr/bin/env bash
# Uploads a model repository to Hugging Face. It refuses to run as any account
# but the one named here, so a stale login cannot publish the model to the
# wrong place.
#
#   hf auth login          # as thecsguy
#   ./hf/upload.sh         # hf/stage-v2 to makase-v2-GGUF, the model of 0.4
#   ./hf/upload.sh v1      # hf/stage to makase-GGUF, the models of 0.1 to 0.3.2
#
# The models before 0.4 write JSON and the one since writes a compact form
# that an older binary cannot read, so they live in two repositories.
set -euo pipefail
ACCOUNT="${HF_ACCOUNT:-thecsguy}"
case "${1:-v2}" in
  v2) name="makase-v2-GGUF" stage="stage-v2" ;;
  v1) name="makase-GGUF" stage="stage" ;;
  *) echo "usage: hf/upload.sh [v2|v1]" >&2; exit 1 ;;
esac
REPO="${HF_REPO:-$ACCOUNT/$name}"
STAGE="$(cd "$(dirname "$0")" && pwd)/$stage"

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
