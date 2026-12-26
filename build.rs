//! With the `llama` feature, builds llama.cpp for the CPU as static libraries
//! and links them in with the shim. Without it, does nothing.
//!
//! `MAKASE_LLAMA_SRC` names a llama.cpp checkout. It defaults to
//! `vendor/llama.cpp`. `MAKASE_LLAMA_BUILD` names an existing static build to
//! reuse, which skips cmake.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rustc-check-cfg=cfg(kernels)");
    #[cfg(feature = "llama")]
    llama::build();
}

#[cfg(feature = "llama")]
mod llama {
    use std::hash::{DefaultHasher, Hash, Hasher};
    use std::path::{Path, PathBuf};
    use std::process::Command;

    fn run(command: &mut Command) {
        let status = command.status().unwrap_or_else(|e| panic!("could not start {command:?}: {e}"));
        assert!(status.success(), "{command:?} failed");
    }

    pub fn build() {
        for name in ["MAKASE_LLAMA_SRC", "MAKASE_LLAMA_BUILD", "MAKASE_CPU", "MAKASE_REPACK"] {
            println!("cargo:rerun-if-env-changed={name}");
        }
        println!("cargo:rerun-if-changed=shim");

        let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
        let src = std::env::var_os("MAKASE_LLAMA_SRC").map(PathBuf::from).unwrap_or_else(|| manifest.join("vendor/llama.cpp"));
        assert!(
            src.join("include/llama.h").is_file(),
            "no llama.cpp at {}. Set MAKASE_LLAMA_SRC to a checkout",
            src.display()
        );
        // What the build reads of it, so another checkout at the same path is
        // built too. Not the whole folder: git writes to its own files there.
        for part in ["CMakeLists.txt", "cmake", "ggml", "include", "src"] {
            // cargo takes a path that is missing for one that changed.
            if src.join(part).exists() {
                println!("cargo:rerun-if-changed={}", src.join(part).display());
            }
        }

        let build = match std::env::var_os("MAKASE_LLAMA_BUILD") {
            Some(dir) => PathBuf::from(dir),
            None => cmake(&src),
        };

        cc::Build::new()
            .cpp(true)
            .std("c++17")
            .file("shim/makase_llama.cpp")
            .include(src.join("include"))
            .include(src.join("ggml/include"))
            .warnings(false)
            .compile("makase_llama");
        kernels(&src);

        println!("cargo:rustc-link-search=native={}", build.join("src").display());
        println!("cargo:rustc-link-search=native={}", build.join("ggml/src").display());
        for lib in ["llama", "ggml", "ggml-cpu", "ggml-base"] {
            println!("cargo:rustc-link-lib=static={lib}");
        }

        let target = std::env::var("CARGO_CFG_TARGET_OS").unwrap();
        if target == "macos" {
            println!("cargo:rustc-link-lib=c++");
            println!("cargo:rustc-link-lib=framework=Accelerate");
        } else {
            // The C++ runtime goes in statically, so the binary needs nothing
            // beyond glibc at run time.
            let target_env = std::env::var("TARGET").unwrap_or_default().replace('-', "_");
            let cxx = std::env::var(format!("CXX_{target_env}"))
                .or_else(|_| std::env::var("CXX"))
                .unwrap_or_else(|_| "c++".into());
            let out = Command::new(&cxx).arg("-print-file-name=libstdc++.a").output().expect("c++ not found");
            let archive = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim().to_string());
            match archive.parent().filter(|_| archive.is_absolute()) {
                Some(dir) => {
                    println!("cargo:rustc-link-search=native={}", dir.display());
                    println!("cargo:rustc-link-lib=static=stdc++");
                }
                None => println!("cargo:rustc-link-lib=stdc++"),
            }
            println!("cargo:rustc-link-lib=pthread");
            println!("cargo:rustc-link-lib=m");
            println!("cargo:rustc-link-lib=dl");
        }
    }

    /// The code that stands in front of ggml's own for most of the work. See
    /// shim/kernels.cpp. The linker's `--wrap` sends the calls for the two
    /// functions there, and macOS has no such thing. A build with
    /// `MAKASE_CPU=native` is for measuring what ggml does by itself.
    fn kernels(src: &Path) {
        let of = |name: &str| std::env::var(name).unwrap_or_default();
        let known = of("CARGO_CFG_TARGET_OS") == "linux" && ["x86_64", "aarch64"].contains(&of("CARGO_CFG_TARGET_ARCH").as_str());
        if !known || of("MAKASE_CPU") == "native" {
            return;
        }
        println!("cargo:rustc-cfg=kernels");
        let mut build = cc::Build::new();
        // Cargo.toml asks for a small binary, and that made these slower than
        // ggml's. A product and a sum must not become one step where the code
        // does not say so, because that rounds differently.
        build.cpp(true).std("c++17").opt_level(3).flag("-ffp-contract=off").warnings(false);
        // ggml, which comes later on the linker's line, is what asks for it.
        build.link_lib_modifier("+whole-archive");
        if of("CARGO_CFG_TARGET_ARCH") == "x86_64" {
            build.flag("-mavx2").flag("-mfma").flag("-mf16c");
        }
        build.files(["shim/kernels.cpp", "shim/attention.cpp", "shim/attention_many.cpp"]);
        build.includes(["ggml/include", "ggml/src", "ggml/src/ggml-cpu"].map(|dir| src.join(dir)));
        build.compile("makase_kernels");
        println!("cargo:rustc-link-arg=-Wl,--wrap=llamafile_sgemm,--wrap=ggml_compute_forward_flash_attn_ext");
    }

    /// CPU only, no OpenMP, no network code. The instruction set is fixed so
    /// the result does not depend on the build machine. On x86-64 that is
    /// AVX2, which every laptop since 2013 has. On aarch64 it is plain ARMv8-A
    /// with NEON, which every 64-bit ARM CPU has. `MAKASE_CPU=native` builds
    /// for the CPU of the build machine instead.
    fn cmake(src: &Path) -> PathBuf {
        // cmake refuses a build directory made from another source path, so
        // each path gets its own.
        let mut path = DefaultHasher::new();
        src.hash(&mut path);
        let build = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join(format!("llama-{:016x}", path.finish()));
        let mut configure = Command::new("cmake");
        configure.arg("-S").arg(src).arg("-B").arg(&build).args([
            "-DCMAKE_BUILD_TYPE=Release",
            "-DBUILD_SHARED_LIBS=OFF",
            "-DGGML_OPENMP=OFF",
            // On by default on macOS only, as a library this file does not
            // link. The build passed and the program died on the first request.
            "-DGGML_BLAS=OFF",
            "-DGGML_CUDA=OFF",
            "-DGGML_METAL=OFF",
            "-DGGML_VULKAN=OFF",
            "-DLLAMA_CURL=OFF",
            "-DLLAMA_OPENSSL=OFF",
            "-DLLAMA_BUILD_TESTS=OFF",
            "-DLLAMA_BUILD_EXAMPLES=OFF",
            "-DLLAMA_BUILD_TOOLS=OFF",
            "-DLLAMA_BUILD_SERVER=OFF",
        ]);
        // llama.cpp can repack 4-bit weights at load into a layout for the
        // widest vector unit the running CPU has. The repacked copy is
        // private memory on top of the mapped file. For the 0.3 model that
        // was 8 MB. The 0.4 model is 4-bit throughout, so the copy is as
        // large as the file: 144 MB at peak with it and 88 MB without, and
        // a cold request took 65 ms with it and 49 ms without, because the
        // copy is made on every start. A warm request in a session is 3 ms
        // slower without it. So it is off, and `MAKASE_REPACK=on` builds it
        // in for measuring the other way. The two builds add the numbers up
        // in another order, so a few replies in a thousand differ.
        let repack = std::env::var("MAKASE_REPACK").as_deref() == Ok("on");
        configure.arg(format!("-DGGML_CPU_REPACK={}", if repack { "ON" } else { "OFF" }));
        let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap();
        let native = std::env::var("MAKASE_CPU").as_deref() == Ok("native");
        match arch.as_str() {
            "x86_64" | "aarch64" if native => configure.arg("-DGGML_NATIVE=ON"),
            "x86_64" => configure.args(["-DGGML_NATIVE=OFF", "-DGGML_AVX=ON", "-DGGML_AVX2=ON", "-DGGML_FMA=ON", "-DGGML_F16C=ON", "-DGGML_BMI2=ON"]),
            // With this off and no -march named, llama.cpp adds no CPU flags,
            // so the compiler's own default applies, which is ARMv8-A. Left
            // unset, llama.cpp would build for the build machine's CPU, and a
            // cloud server has SVE where a laptop does not.
            "aarch64" => configure.arg("-DGGML_NATIVE=OFF"),
            _ => &mut configure,
        };
        run(&mut configure);
        let jobs = std::env::var("NUM_JOBS").unwrap_or_else(|_| "4".into());
        run(Command::new("cmake").arg("--build").arg(&build).args(["--target", "llama", "-j", &jobs]));
        build
    }
}
