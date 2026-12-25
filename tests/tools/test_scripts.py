#!/usr/bin/env python3
"""Runs install.sh, tools/bench.py and train/sync.sh with stand-ins.

    python3 tests/tools/test_scripts.py

A scratch HOME takes the place of the real one, and no box is contacted.
"""
import importlib.util
import os
import subprocess
import tempfile
import threading
import unittest
from pathlib import Path

root = Path(__file__).resolve().parent.parent.parent


class Scripts(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.work = Path(scratch.name).resolve()
        for folder in ("fake", "home", "elsewhere/build"):
            (self.work / folder).mkdir(parents=True)
        self.env = {k: v for k, v in os.environ.items() if not k.startswith(("XDG_", "MAKASE_"))}
        self.env.update(HOME=str(self.work / "home"), PATH=f"{self.work / 'fake'}:{os.environ['PATH']}")

    def program(self, name, text):
        path = self.work / name
        path.write_text(text)
        path.chmod(0o755)
        return path

    def run_in(self, folder, *command):
        return subprocess.run([str(part) for part in command], cwd=folder, env=self.env, capture_output=True, text=True, timeout=60)

    def test_install_takes_paths_from_where_it_was_called(self):
        self.program("fake/omarchy", "#!/bin/sh\nexit 0\n")
        self.program("fake/omarchy-shell", "#!/bin/sh\nexit 0\n")
        here = self.work / "elsewhere"
        mine = self.program("elsewhere/build/mine", "#!/bin/sh\necho mine\n")
        self.program("elsewhere/bare", "#!/bin/sh\necho mine\n")
        self.program("elsewhere/with a space", "#!/bin/sh\necho mine\n")
        script = root / "install.sh"
        installed = self.work / "home/.config/omarchy/plugins/io.github.itsthecsguy.makase/bin"
        for folder, how, binary in (
            (here, script, "./build/mine"),
            (here, script, "build/mine"),
            (here, script, "bare"),
            (here, script, "with a space"),
            (here / "build", script, "../bare"),
            (here, script, mine),
            (here, os.path.relpath(script, here), "build/mine"),
            (root, "./install.sh", mine),
            (root, "./install.sh", os.path.relpath(mine, root)),
        ):
            with self.subTest(how=str(how), binary=str(binary)):
                run = self.run_in(folder, "bash", how, "--binary", binary)
                self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
                self.assertEqual([file.read_text() for file in installed.glob("*/makase")], ["#!/bin/sh\necho mine\n"])
        run = self.run_in(here, "bash", script, "--binary", "no-such-file")
        self.assertEqual(run.returncode, 1)
        self.assertIn("no-such-file is not a program", run.stderr)

    def test_install_help_works_from_anywhere(self):
        for folder in (root, root.parent, self.work):
            for flag in ("-h", "--help"):
                run = self.run_in(folder, "bash", os.path.relpath(root / "install.sh", folder), flag)
                self.assertIn("--binary <file>", run.stdout, run.stderr)
                self.assertEqual(run.returncode, 0)
        self.assertEqual(self.run_in(self.work, "bash", root / "install.sh", "--nonsense").returncode, 2)

    def test_bench_reads_a_session_that_says_a_lot(self):
        binary = self.program(
            "makase",
            """#!/usr/bin/env python3
import json, sys
for line in sys.stdin:
    line = json.loads(line)
    if line["op"] == "quit":
        break
    print("x" * 400 + "\\npeak memory 12.5 MB", file=sys.stderr, flush=True)
    print(json.dumps({"event": "proposal", "seq": line["seq"]}), flush=True)
""",
        )
        spec = importlib.util.spec_from_file_location("bench", root / "tools/bench.py")
        bench = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(bench)
        bench.TIME = []
        for runs in (1, 10, 100):
            with self.subTest(runs=runs):
                got = []
                worker = threading.Thread(target=lambda: got.append(bench.live(str(binary), self.env, runs)), daemon=True)
                worker.start()
                worker.join(30)
                self.assertTrue(got, "it hangs")
                self.assertEqual(got[0]["peak_rss_mb"], 12.5)
                self.assertEqual({row["event"] for row in got[0]["requests"].values()}, {"proposal"})

    def sync(self, cargo, built=True):
        """Runs train/sync.sh against a folder in place of the box."""
        box = self.work / "box"
        (box / "makase-target/release").mkdir(parents=True, exist_ok=True)
        binary = box / "makase-target/release/makase"
        binary.write_text("an earlier build") if built else binary.unlink(missing_ok=True)
        self.program("fake/cargo", f"#!/bin/sh\n{cargo}\n")
        self.program(
            "fake/instabox",
            f"""#!/usr/bin/env bash
if [ "$1" = push ]; then cp "$3" "{box}/$(basename "$4")"; exit; fi
echo "instabox: connected"
exec bash -c "$(sed 's|/data/workspace|{box}|g' <<< "${{@: -1}}")"
""",
        )
        return self.run_in(self.work, root / "train/sync.sh")

    def test_a_build_that_fails_on_the_box_fails_the_sync(self):
        for cargo in ("echo 'error[E0308]: mismatched types' >&2; exit 101", "exit 101", "echo 'killed' >&2; exit 137"):
            with self.subTest(cargo):
                self.assertNotEqual(self.sync(cargo).returncode, 0)
        self.assertNotEqual(self.sync("exit 0", built=False).returncode, 0)

    def test_a_build_that_works_on_the_box_passes(self):
        for cargo in ("echo '    Finished release' >&2", "exit 0", "echo 'warning: unused' >&2", "echo '   Compiling makase'"):
            with self.subTest(cargo):
                run = self.sync(cargo)
                self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
                self.assertIn("release/makase", run.stdout)
                self.assertNotIn("instabox:", run.stdout)


if __name__ == "__main__":
    unittest.main()
