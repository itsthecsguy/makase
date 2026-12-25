#!/usr/bin/env python3
"""Runs parts of tools/update-rehearsal.sh with stand-ins, on any machine.

    python3 tests/tools/test_rehearsal.py

The whole script needs Linux, two models and two builds. These are the parts
that decide whether a bad build or a wrong answer can pass.
"""
import json
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

root = Path(__file__).resolve().parent.parent.parent
script = (root / "tools/update-rehearsal.sh").read_text()

# Answers like `makase session`: of the requests that wait, only the newest is
# worked out. The pause lets a sender that does not wait for answers catch up.
SESSION = '''#!/usr/bin/env python3
import json, os, select, sys, time
held = b""
def waiting():
    return select.select([0], [], [], 0)[0]
def say(event):
    print(json.dumps(event), flush=True)
def request(line):
    try:
        return json.loads(line).get("op") == "ask"
    except ValueError:
        return False
while True:
    while b"\\n" not in held:
        got = os.read(0, 65536)
        if not got:
            sys.exit()
        held += got
    time.sleep(0.05)
    while waiting():
        got = os.read(0, 65536)
        if not got:
            break
        held += got
    *lines, held = held.split(b"\\n")
    for at, line in enumerate(lines):
        if b'"quit"' in line:
            sys.exit()
        if not request(line):
            say({"event": "error"})
            continue
        seq = json.loads(line)["seq"]
        if any(request(later) for later in lines[at + 1:]):
            say({"event": "skipped", "seq": seq})
            continue
        print("prompt 9 tokens (160 cached)", file=sys.stderr, flush=True)
        say({"event": "proposal", "seq": seq})
'''


def function(name):
    return re.search(rf"^{name}\(\) \{{(?:[^\n]*\}}$|.*?^\}}$)", script, re.M | re.S).group(0)


class Rehearsal(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.work = Path(scratch.name)
        (self.work / "fake").mkdir()

    def program(self, name, text):
        path = self.work / "fake" / name
        path.write_text(text)
        path.chmod(0o755)
        return path

    def bash(self, text):
        env = {**os.environ, "PATH": f"{self.work / 'fake'}:/usr/bin:/bin"}
        return subprocess.run(["bash", "-c", "set -uo pipefail\nfailed=0\n" + text], env=env, capture_output=True, text=True, timeout=60)

    def build(self, cargo, built=True):
        """Runs `build b model` with this in place of cargo, where the last run may have left a binary."""
        for folder in ("src/src", "target/release"):
            (self.work / folder).mkdir(parents=True, exist_ok=True)
        old = self.work / "target/release/makase"
        old.unlink(missing_ok=True)
        if built:
            old.write_text("the binary of an earlier run")
        self.program("cargo", "#!/bin/sh\n" + cargo)
        for name, says in (("stat", "9"), ("sed", ""), ("sha256sum", "abc  model")):
            self.program(name, f"#!/bin/sh\necho '{says}'\n")
        return self.bash(f"work='{self.work}' CARGO_TARGET_DIR='{self.work}/target'\n{function('sha_of')}\n{function('build')}\nbuild b model\necho went on")

    def test_a_failed_build_stops_the_rehearsal(self):
        for cargo in (
            "echo 'error[E0308]: mismatched types' >&2\necho '  --> src/main.rs:1:1' >&2\nexit 101",
            "exit 101",
            "echo 'could not find Cargo.toml' >&2\nexit 1",
            "kill -9 $$",
        ):
            with self.subTest(cargo):
                run = self.build(cargo)
                self.assertNotIn("went on", run.stdout)
                self.assertEqual(run.returncode, 1)
        self.assertIn("mismatched types", self.build("echo 'error[E0308]: mismatched types' >&2\nexit 101").stderr)
        self.assertEqual(self.build("exit 0", built=False).returncode, 1, "no binary to copy")

    def test_a_build_that_worked_goes_on(self):
        for cargo in ("exit 0", "echo '    Finished release'", "echo 'warning: unused' >&2\necho '  --> src/main.rs:1:1' >&2", "echo 'error handling is fun'"):
            with self.subTest(cargo):
                self.assertIn("went on", self.build(cargo).stdout)

    def test_each_request_waits_for_the_answer_before_it(self):
        makase = self.program("makase", SESSION)
        start = f"makase='{makase}' work='{self.work}'\n{function('line')}\n{function('session')}\n"

        def events(lines):
            run = self.bash(start + "{ " + lines + " } | session")
            return [json.loads(line) for line in run.stdout.splitlines()]

        three = events("""line 1 one; line 2 two; line 3 three; echo '{"op":"quit"}';""")
        self.assertEqual([(e["event"], e["seq"]) for e in three], [("proposal", 1), ("proposal", 2), ("proposal", 3)])
        self.assertEqual((self.work / "session.err").read_text().count("cached)"), 3)
        self.assertEqual([e["event"] for e in events("line 4 one; echo 'not json'; line 6 two;")], ["proposal", "error", "proposal"])
        self.assertEqual(len(events("line 7 one;")), 1)
        self.assertEqual(events("""echo '{"op":"quit"}';"""), [])
        self.assertEqual(events("true;"), [])
        makase.write_text(SESSION.replace("sys.exit()", "sys.exit(17)"))
        run = self.bash(start + "{ line 1 one; } | session")
        self.assertEqual(len(run.stdout.splitlines()), 2)
        self.assertIn("ended with 17", run.stdout)


if __name__ == "__main__":
    unittest.main()
