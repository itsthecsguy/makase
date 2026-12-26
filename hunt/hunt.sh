# Every check that CI and the notes ask for, on this processor type.
set -uo pipefail
uname -m; grep -m1 -E 'model name|CPU part' /proc/cpuinfo; export DEBIAN_FRONTEND=noninteractive
(sudo apt-get update -qq; sudo apt-get install -y -qq libegl1 libgl1 libxkbcommon0 libdbus-1-3 libfontconfig1) >/dev/null 2>&1
pip install -q --break-system-packages PySide6-Essentials==6.12.1 2>&1 | tail -1
bad=0; say() { echo "== $1: exit $2"; [ "$2" = 0 ] || bad=1; }
python3 tools/check-plugin.py; say check-plugin $?
for f in prompt hints wire; do python3 train/$f.py >$OUT/$f.txt 2>&1; say "train/$f.py" $?; done
for i in 1 2 3; do python3 tests/box/test_box.py > $OUT/box$i.txt 2>&1; say "box tests" $?; tail -3 $OUT/box$i.txt; done
for t in tests/tools/test_*.py; do python3 $t > $OUT/$(basename $t).txt 2>&1; say $t $?; tail -2 $OUT/$(basename $t).txt; done
rustup component add clippy rustfmt >/dev/null 2>&1
cargo fmt --check; say fmt $?
cargo clippy --release --locked --all-targets --features llama -- -D warnings > $OUT/clippy.txt 2>&1; say "clippy with the model" $?; tail -2 $OUT/clippy.txt
cargo test --release --locked --features llama > $OUT/test.txt 2>&1; say "cargo test with the model" $?; grep -E "test result|FAILED|failed" $OUT/test.txt | head
python3 tools/model-check.py $NEW > $OUT/model-check.txt 2>&1; echo "model-check exit $?"; tail -8 $OUT/model-check.txt
python3 tools/guess-check.py $NEW > $OUT/guess-check.txt 2>&1; echo "guess-check exit $?"; tail -3 $OUT/guess-check.txt
exit $bad
