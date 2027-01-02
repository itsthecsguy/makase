# One part of the checks. Its whole output goes to out/log.txt, its exit code to out/code.
set -uo pipefail
case "$PART" in
  lint) run() { cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings; } ;;
  tests) run() { cargo test --locked --no-fail-fast; } ;;
  words) run() { "$NEW" policy | diff - train/policy.json && echo "policy same" && "$NEW" cards >/dev/null && python3 tools/words-check.py "$NEW"; } ;;
  words-*) run() { "$NEW" policy | diff - train/policy.json && echo "policy same" && "$NEW" cards >/dev/null && python3 hunt/words.py "$NEW" "${PART#words-}" 6; } ;;
  half-a) run() { python3 tools/everyday.py "$NEW" "$MODEL" a; } ;;
  half-b) run() { python3 tools/everyday.py "$NEW" "$MODEL" b; } ;;
  model) run() { python3 tools/model-check.py "$NEW"; } ;;
  guess) run() { python3 tools/guess-check.py "$NEW"; python3 tools/typing-check.py "$NEW"; } ;;
  ask) run() { python3 hunt/ask.py "$NEW" "$MODEL" hunt/requests.txt out/answers.jsonl; } ;;
esac
run 2>&1 | tee out/log.txt; code=${PIPESTATUS[0]}; echo "$code" > out/code; exit "$code"
