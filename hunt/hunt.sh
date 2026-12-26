set -u
sudo apt-get install -y -qq linux-tools-common linux-tools-$(uname -r) >/dev/null 2>&1 || sudo apt-get install -y -qq linux-tools-generic >/dev/null 2>&1
sudo sysctl -q kernel.perf_event_paranoid=-1 kernel.kptr_restrict=0
grep -m1 -E "^flags|^Features" /proc/cpuinfo | tr ' ' '\n' | grep -E "avx|vnni|amx|asimddp|i8mm|sve" | tr '\n' ' '; echo
MAKASE_LLAMA_SRC="$PWD/vendor/llama.cpp" cargo test --release --locked --features llama --test kernels -- --nocapture 2>&1 | tail -5
CARGO_PROFILE_RELEASE_STRIP=none MAKASE_LLAMA_SRC="$PWD/vendor/llama.cpp" cargo build --release --locked --features llama 2>&1 | tail -1; cp target/release/makase bin/named
timeout 1900 python3 hunt/times.py
