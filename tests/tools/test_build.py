#!/usr/bin/env python3
"""Builds a small crate with this build.rs and a small stand-in for llama.cpp.

    python3 tests/tools/test_build.py

Needs cargo and cmake, and the `cc` crate in cargo's cache. Everything goes to
a scratch folder.
"""
import os
import re
import shutil
import subprocess
import tempfile
import time
import unittest
from pathlib import Path

root = Path(__file__).resolve().parent.parent.parent
CMAKE = """cmake_minimum_required(VERSION 3.14)
project(llama C)
add_subdirectory(src)
add_subdirectory(ggml/src)
add_dependencies(llama ggml ggml-cpu ggml-base)
"""


@unittest.skipUnless(shutil.which("cargo") and shutil.which("cmake"), "needs cargo and cmake")
class Build(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.crate = Path(scratch.name).resolve() / "crate"
        for folder in ("src", "shim"):
            (self.crate / folder).mkdir(parents=True)
        for name in ("build.rs", "Cargo.lock"):
            shutil.copy(root / name, self.crate / name)
        # The same package, without what it needs beside the build script.
        (self.crate / "Cargo.toml").write_text(re.sub(r"\[profile\.release\].*", "", (root / "Cargo.toml").read_text(), flags=re.S))
        (self.crate / "shim/makase_llama.cpp").write_text('#include "llama.h"\nextern "C" int shim(void) { return llama_word(); }\n')
        for name in ("kernels.cpp", "attention.cpp"):
            (self.crate / "shim" / name).write_text("")
        (self.crate / "src/main.rs").write_text('extern "C" { fn shim() -> i32; }\nfn main() { println!("{}", unsafe { shim() }) }\n')
        self.vendor = self.crate / "vendor/llama.cpp"

    def checkout(self, where, word):
        """A stand-in for llama.cpp that answers with `word`."""
        shutil.rmtree(where, ignore_errors=True)
        for folder in ("include", "src", "ggml/include", "ggml/src"):
            (where / folder).mkdir(parents=True)
        (where / "CMakeLists.txt").write_text(CMAKE)
        (where / "include/llama.h").write_text('extern "C" int llama_word(void);\n')
        (where / "src/CMakeLists.txt").write_text("add_library(llama STATIC llama.c)\n")
        (where / "src/llama.c").write_text(f"int llama_word(void) {{ return {word}; }}\n")
        (where / "ggml/src/CMakeLists.txt").write_text("".join(f"add_library({name} STATIC {name}.c)\n" for name in ("ggml", "ggml-cpu", "ggml-base")))
        for name in ("ggml", "ggml-cpu", "ggml-base"):
            (where / f"ggml/src/{name}.c").write_text(f"int {name.replace('-', '_')}_word(void) {{ return 0; }}\n")

    def says(self, source=None):
        """What the built program prints, and whether the build script ran for it."""
        env = {k: v for k, v in os.environ.items() if not k.startswith(("MAKASE_", "CARGO_"))}
        env.update({"CARGO_TARGET_DIR": str(self.crate / "target")}, **({"MAKASE_LLAMA_SRC": str(source)} if source else {}))
        time.sleep(1.1)  # Some file systems keep times to the second.
        run = subprocess.run(["cargo", "run", "-v", "--offline", "--features", "llama"], cwd=self.crate, env=env, capture_output=True, text=True)
        self.assertEqual(run.returncode, 0, run.stderr[-3000:])
        # cargo 1.100 spells the name of the build script with underscores.
        return run.stdout.strip(), bool(re.search(r"build[-_]script[-_]build`", run.stderr))

    def test_another_llama_cpp_is_built(self):
        self.checkout(self.vendor, 1)
        self.assertEqual(self.says(), ("1", True))
        self.assertEqual(self.says(), ("1", False), "nothing changed, so nothing is built")

        # Replaced at the same path, as install.sh and tools/build-release.sh do it.
        self.checkout(self.vendor, 2)
        self.assertEqual(self.says(), ("2", True))
        # One file changed by hand.
        (self.vendor / "src/llama.c").write_text("int llama_word(void) { return 3; }\n")
        self.assertEqual(self.says(), ("3", True))
        # git keeps its own files in the checkout, and looking at them is no change.
        (self.vendor / ".git").mkdir()
        self.says()
        (self.vendor / ".git/index").write_text("refreshed")
        self.assertEqual(self.says(), ("3", False))

        # Another checkout, and back.
        other = self.crate / "other"
        self.checkout(other, 4)
        self.assertEqual(self.says(other), ("4", True))
        self.assertEqual(self.says(self.vendor), ("3", True))
        self.assertEqual(self.says()[0], "3")
        self.checkout(other, 5)
        self.assertEqual(self.says(other), ("5", True))


if __name__ == "__main__":
    unittest.main()
