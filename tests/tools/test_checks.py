#!/usr/bin/env python3
"""Breaks a copy of the files that the two checks read, and expects a complaint.

    python3 tests/tools/test_checks.py

These are tools/check-plugin.py, and the parts of tools/omarchy-check.py that
need no checkout of Omarchy.
"""
import json
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

root = Path(__file__).resolve().parent.parent.parent


# The line of Makase.qml that every command goes through.
RUNS = "proc.command = [root.binary].concat(args)"


class CheckPlugin(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.copy = Path(scratch.name)
        for name in ("plugin", "tools", "src"):
            shutil.copytree(root / name, self.copy / name, ignore=shutil.ignore_patterns("__pycache__"))
        for name in ("Cargo.toml", "LICENSE", "NOTICE"):
            shutil.copy(root / name, self.copy / name)

    def says(self, file="plugin/ui/Makase.qml", old="", new=""):
        """What the check says with `old` replaced in one file. The file is put back."""
        path = self.copy / file
        text = path.read_text()
        self.assertIn(old, text)
        path.write_text(text.replace(old, new, 1))
        run = subprocess.run([sys.executable, str(self.copy / "tools/check-plugin.py")], capture_output=True, text=True)
        path.write_text(text)
        return run.stdout + run.stderr

    def test_a_request_in_a_command_line_is_found(self):
        for old, new in (
            ('root.run(["ask"], strings.t("thinking"), text)', 'root.run(["ask", text], strings.t("thinking"))'),
            ('if (root.sessionFailed) root.run(["ask"], strings.t("thinking"), text)', 'if (root.sessionFailed) root.run(["ask", text], strings.t("thinking"))'),
            ('root.run(["ask"], strings', 'root.run(["ask", input.text.trim()], strings'),
            ('root.run(["ask"], strings', 'root.run(["ask"].concat(text), strings'),
            ('root.run(["ask"], strings', 'root.run([\n      "ask",\n      root.pending\n    ], strings'),
            ('root.run(["ask"], strings', 'root.run(["ask", `${text}`], strings'),
            ('command: [root.binary, "session"]', 'command: [root.binary, "session", root.pending]'),
            ("proc.command = [root.binary].concat(args)", "proc.command = [root.binary].concat(args, root.say)"),
            ('proc.command = [root.binary, "setup", "--model-only", "--json"]', 'proc.command = [root.binary, "setup", input.text]'),
            (RUNS, 'proc.command = [root.binary].concat(args)\n      .concat([text])'),
            (RUNS, 'proc.command = [root.binary].concat(root.livePreview ? [text] : args)'),
            (RUNS, 'proc["command"] = [root.binary, "ask", text]'),
            (RUNS, 'proc["command"] = ["makase", "ask", text]'),
            (RUNS, RUNS + '\n    proc.command.push(root.pending)'),
            (RUNS, RUNS + '\n    Quickshell.execDetached([root.binary, "ask", text])'),
            (RUNS, RUNS + '\n    Quickshell.execDetached(["makase", "ask", text])'),
            (RUNS, RUNS + '\n    proc.exec([root.binary, "ask", text])'),
            (RUNS, RUNS + '\n    proc.exec({ "command": [root.binary, "ask", text] })'),
            (RUNS, RUNS + '\n    proc.exec({ command: ["makase", "ask", text] })'),
            (RUNS, RUNS + '\n    const line = [ root.binary, "ask", root.say ]'),
            (RUNS, RUNS + '\n    const name = text.replace(/^file:\\/\\//, ""); root.run(["ask", text])'),
            ('root.run(["ask"], strings', 'root.run (["ask", text], strings'),
            ('root.run(["ask"], strings', 'const args = ["ask", text]; root.run(args, strings'),
            ("  Process {\n    id: proc\n", '  Process {\n    command: {\n      return [root.binary, "ask", root.pending]\n    }\n  }\n\n  Process {\n    id: proc\n'),
            ("  Process {\n    id: proc\n", '  Process {\n    command: {\n      return ["makase", "ask", root.pending]\n    }\n  }\n\n  Process {\n    id: proc\n'),
        ):
            with self.subTest(new):
                self.assertIn("never into a command line", self.says(old=old, new=new))

    def test_other_command_lines_are_fine(self):
        for old, new in (
            ("", ""),
            ('root.run(["ask"], strings', 'root.run( ["ask", "--json"], strings'),
            ('root.run(["ask"], strings', 'root.run([ "ask" ], strings'),
            ('root.run(["ask"], strings', "root.run(['ask'], strings"),
            ("// An argument list", "// The [text] of root.run(args) and an argument list"),
            ('proc.command = [root.binary, "setup"', 'proc.command = [root.binary, "setup", "--plain"'),
            ('proc.command = [root.binary, "setup"', 'proc.command = [root.binary, "a [text", "\\"text\\"", "text"'),
            (RUNS, 'proc.command = [root.binary].concat(root.livePreview ? ["--json"] : args)'),
            (RUNS, "// The command: what to run\n    /* command = text */\n    " + RUNS),
            (RUNS, RUNS + '\n    const shown = { command: strings.t("thinking") }'),
            (RUNS, RUNS + '\n    if (proc.command === text) return'),
            ('command: [root.binary, "session"]', 'command: [root.binary, "session"]\n    environment: ({ HOME: text })'),
        ):
            with self.subTest(new):
                self.assertIn("is consistent", self.says(old=old, new=new))

    def test_an_event_the_box_does_not_know_is_found_in_any_file(self):
        for file in ("answer", "session", "main", "setup", "apply", "slash"):
            with self.subTest(file):
                said = self.says(f"src/{file}.rs", "\nuse ", '\nconst X: &str = r#""event": "strange""#;\nuse ')
                self.assertIn("does not handle the `strange` event", said)


class OmarchyCheck(unittest.TestCase):
    """A checkout of Omarchy made from the fixtures, and a makase that finds nothing wrong."""

    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.omarchy, self.binary = Path(scratch.name) / "omarchy", Path(scratch.name) / "makase"
        for folder in ("bin", "default/omarchy", "manual"):
            (self.omarchy / folder).mkdir(parents=True)
        self.program(self.omarchy / "bin/omarchy", f"cat '{self.omarchy}/commands.json'")
        self.program(self.binary, """case "$1" in policy) echo '{"rules": [], "routes": []}' ;; *) echo "ok   Omarchy commands found" ;; esac""")
        shutil.copy(root / "tests/fixtures/menu-4.6.1.jsonc", self.omarchy / "default/omarchy/omarchy-menu.jsonc")
        for line in (root / "src/data/manual.tsv").read_text().splitlines():
            if not line.startswith("#"):
                page = line.split("\t")[0].split("#")[0]
                (self.omarchy / "manual" / f"01-{page}.md").write_text("")
        self.commands = json.loads((root / "tests/fixtures/commands-4.6.0.json").read_text())["commands"]
        self.reads = re.search(r'READS = """\n(.*?)\n"""', (root / "tools/omarchy-check.py").read_text(), re.S).group(1).split("\n")

    def program(self, path, text):
        path.write_text(f"#!/bin/sh\n{text}\n")
        path.chmod(0o755)

    def says(self, commands):
        (self.omarchy / "commands.json").write_text(json.dumps({"commands": commands}))
        run = subprocess.run([sys.executable, str(root / "tools/omarchy-check.py"), str(self.omarchy), str(self.binary)], capture_output=True, text=True)
        self.assertEqual(run.stderr, "")
        return run.stdout

    def test_nothing_is_gone_from_the_kept_list(self):
        self.assertTrue(self.says(self.commands).startswith("ok "), self.says(self.commands))

    def test_each_command_that_goes_is_missed(self):
        for command in self.reads:
            with self.subTest(command):
                route, left = command, []
                while not left or len(left) == len(self.commands):
                    left = [c for c in self.commands if route not in [c["route"], *c.get("routes", []), *c.get("aliases", [])]]
                    route = route.rpartition(" ")[0]
                self.assertIn(f"FAIL `{command}`", self.says(left))

    def test_a_word_a_command_no_longer_takes_is_missed(self):
        for route, word in (("omarchy bar", "position"), ("omarchy bar", "get"), ("omarchy dock", "visibility"), ("omarchy battery limit", "status"), ("omarchy bar", "background")):
            with self.subTest(route, word=word):
                left = json.loads(json.dumps(self.commands))
                for command in left:
                    if command["route"] == route:
                        command["args"] = re.sub(rf"\b{word}\b", "", command["args"])
                self.assertIn(f"FAIL `{route} {word}`", self.says(left))

    def test_every_command_the_source_reads_with_is_looked_for(self):
        pattern = r"""self\.(?:says|one_of|ends_well)\(\s*"([^"]+)"|\.(?:run|json)\(\s*"omarchy",\s*"([^"]+)"|(?:"omarchy",|\b(?:flag|names)\(sys,)\s*&(?:words\(&)?\[([^\]]+)\]"""
        read = set()
        for file in sorted((root / "src").glob("*.rs")):
            for found in re.finditer(pattern, file.read_text().split("#[cfg(test)]")[0]):
                said = next(group for group in found.groups() if group)
                read.add("omarchy " + (" ".join(re.findall(r'"([^"]+)"', said)) or said))
        # The list of commands is what everything else is looked up in.
        read.remove("omarchy commands --all --json")
        self.assertGreater(len(read), 30)
        self.assertEqual([command for command in sorted(read) if not any(f"{command} ".startswith(f"{known} ") for known in self.reads)], [])


if __name__ == "__main__":
    unittest.main()
