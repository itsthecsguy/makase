set -u
LIB=$(dirname "$(dirname "$(find target/release/build -name libllama.a | xargs ls -t | head -1)")")
G=vendor/llama.cpp/ggml; INC="-I$G/include -I$G/src -I$G/src/ggml-cpu"; V=""; X=""; [ "$(uname -m)" = x86_64 ] && V="-mavx2 -mfma -mf16c" X=1
END="-Wl,--start-group $LIB/ggml/src/libggml-cpu.a $LIB/ggml/src/libggml-base.a -Wl,--end-group -lpthread -ldl -lm"; W="-Wl,--wrap=llamafile_sgemm,--wrap=ggml_compute_forward_flash_attn_ext"
CC="g++ -g -O3 -std=c++17 -ffp-contract=off $V $INC"
make_() { local n=$1 d=$2; $CC -c $d/kernels.cpp -o hunt/$n-k.o && $CC -c $d/attention.cpp -o hunt/$n-a.o && g++ -O2 -std=c++17 -DMINE $INC hunt/bench.cpp hunt/$n-k.o hunt/$n-a.o $W $END -o hunt/bench-$n || echo "error $n"; }
v() { rm -rf hunt/$1; cp -r shim hunt/$1; sed -i "$2" hunt/$1/$3; cmp -s shim/$3 hunt/$1/$3 && echo "$1 is the same"; make_ $1 hunt/$1; }
for x in $(cd hunt; ls att-*.cpp | sed "s,att-,,; s,.cpp,,"); do cp -r shim hunt/$x; case $x in o-*) cp hunt/old/* hunt/$x/;; esac; cp hunt/att-$x.cpp hunt/$x/attention.cpp; make_ $x hunt/$x; done
make_ old hunt/old; make_ new shim
for i in 1 2 3; do for b in old new $(cd hunt; ls att-*.cpp | sed "s,att-,,; s,.cpp,,"); do hunt/bench-$b $b 1 ""; done; done
