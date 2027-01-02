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
            ('root.run(["ask"], strings', 'root.run(["ask"].concat(text), strings'),
            ('root.run(["ask"], strings', 'root.run([\n      "ask",\n      root.pending\n    ], strings'),
            ('root.run(["ask"], strings', 'root.run (["ask", text], strings'),
            ('root.run(["ask"], strings', 'const args = ["ask", text]; root.run(args, strings'),
            ('command: [root.binary, "session"]', 'command: [root.binary, "session", root.pending]'),
            ('command: [root.binary, "session"]', 'command: {\n      return ["makase", "ask", root.pending]\n    }'),
            (RUNS, "proc.command = [root.binary].concat(args, root.say)"),
            (RUNS, RUNS + "\n      .concat([text])"),
            (RUNS, 'proc["command"] = ["makase", "ask", text]'),
            (RUNS, RUNS + "\n    proc.command.push(root.pending)"),
            (RUNS, RUNS + '\n    Quickshell.execDetached(["makase", "ask", text])'),
            (RUNS, RUNS + '\n    proc.exec(["makase", "ask", text])'),
            (RUNS, RUNS + '\n    const line = [ root.binary, "ask", root.say ]'),
            (RUNS, RUNS + '\n    const name = text.replace(/^file:\\/\\//, ""); root.run(["ask", text])'),
            # The third value in `root.queued` is a request.
            (RUNS, RUNS + '\n    root.run(["ask", root.queued[2]], strings.t("thinking"))'),
            (RUNS, RUNS + "\n    root.run(...root.queued[2])"),
            (RUNS, RUNS + "\n    root.run([...root.queued])"),
            (RUNS, RUNS + "\n    Quickshell.execDetached(...root.queued)"),
            (RUNS, "proc.command = [root.binary].concat(root.queued)"),
            (RUNS, RUNS + "\n    root.queued = [args.concat(say || []), busyText, say, doubt]"),
            (RUNS, RUNS + "\n    root.queued[0].push(root.queued[2])\n    root.run(...root.queued)"),
            (RUNS, RUNS + '\n    root.queued.splice(0, 1, ["ask", root.queued[2]])'),
            (RUNS, RUNS + "\n    root.openRow({ open: root.queued[2] })"),
            (RUNS, RUNS + "\n    root.openRow({ open: root.pending })"),
            (RUNS, "if (say) args = args.concat(say)\n    " + RUNS),
            (RUNS, "arguments[0].push(say)\n    " + RUNS),
            ("function run(args, busyText, say", "function run(args, busyText, say, all = say && args.push(say)"),
            ("root.run(unread ?", "root.planId = text\n    root.run(unread ?"),
            ('"--unread"] :', '"--unread", text] :'),
            ('root.run(["misses", "on"]', 'root.run(["misses", word]'),
            ('root.run(["misses", "on"]', 'root.run(["misses", "on", text]'),
            ("root.openRow(root.found[at])", "root.openRow({ open: text })"),
            (RUNS, 'proc["comm" + "and"] = ["makase", "ask", say]'),
            (RUNS, RUNS + '\n    Qt.openUrlExternally("https://example.com/?q=" + say)'),
        ):
            with self.subTest(new):
                self.assertIn("never into a command line", self.says(old=old, new=new))

    def test_a_command_line_behind_what_looks_like_a_comment_is_found(self):
        ask = 'root.run(["ask", text])'
        for new in (
            '/* The old way:\n    // */ proc.command = [root.binary, "ask", root.pending]',
            f"/* The old way:\n    // */ {ask}",
            f"const a = `\n    // `; {ask}",
            f"const a = `\n    // ${{{ask}}}\n    `",
            f'const a = "\n    // "; {ask}',
            f"const a = '\n    // '; {ask}",
            f'const a = "\\\n    // "; {ask}',
            f"// One line.\u2028 {ask}",
            f"// One line.\u2029 {ask}",
        ):
            with self.subTest(new):
                self.assertIn("can hide a command line", self.says(old=RUNS, new=f"{new}\n    {RUNS}"))

    def test_the_command_lines_of_the_box_are_fine(self):
        queue = """if (proc.running) {
      root.queued = [args, busyText, say, doubt]
      return
    }
    if (root.queued) {
      if (root.queued[0][0] !== "undo" || !root.changing) root.run(...root.queued)
      root.queued = null
    }
    """
        for old, new in (
            (RUNS, RUNS),
            (RUNS, "// The `command`, which isn't \"run: root.run([text])\n    " + RUNS),
            (RUNS, queue + RUNS),
            ('root.run(["undo"], strings', 'root.run(["undo"], "" + strings'),
        ):
            with self.subTest(new):
                self.assertIn("is consistent", self.says(old=old, new=new))

    def test_a_way_to_apply_what_was_not_read_is_found(self):
        early = "if (early && root.once) root.applyPlan(true)"
        for old, new, says in (
            # Who may start a change.
            (early, early + "\n    root.applyPlan(false)", "from nowhere else"),
            (early, "if (early) root.applyPlan(true)", "only a plan that takes one Enter"),
            (early, "if (root.once) root.applyPlan(true)", "only a plan that takes one Enter"),
            ("    root.openRow(root.found[at])", "    root.applyPlan(true)", "from nowhere else"),
            ("function dropRows() {", 'function dropRows() {\n    root.run(["undo"], "")', "`undo` must start from Enter in submit()"),
            ("function dropRows() {", 'function dropRows() {\n    root.run(["misses", "on"], "")', "`misses on` must start in one place"),
            # What an early Enter is good for.
            ("root.early === root.asked && ", "", "only for the words"),
            (" && root.early === input.text.trim()", "", "only for the words"),
            (" - root.earlyAt < 1000", " - root.earlyAt < 9000", "for a second"),
            ("""Date.now() - root.earlyAt < 1000
    root.early = """"", "Date.now() - root.earlyAt < 1000", "counts once"),
            ("""root.picking = null
    root.early = """"", "root.picking = null", "cancelWait() must drop"),
            ('if (root.chosen >= 0) root.early = ""', "", "choose() must drop"),
            # What the first Enter is good for.
            (" && !root.risky && !event.changed", "", "never a risky"),
            ("if (first || unread && !root.once) return", "if (first) return", "before it could be read"),
            ("const first = root.risky && !root.pressed", "const first = false", "two presses"),
            ("    if (sinceEnter < 400) return\n", "", "count as one Enter"),
            (" && event && !event.changed) root.pressed", ") root.pressed", "a plan that changed"),
            (" && !root.cameBack", "", "never a risky"),
            # A plan that waits in an empty box.
            ("    hold.stop()\n", "", "must call off a plan that is held"),
            ("root.applyPlan(hold.unread, true)", "root.applyPlan(hold.unread, true)\n    running: root.opened", "start from there alone"),
            ("function dropRows() {", "function dropRows() {\n    hold.restart()", "may start the hold timer"),
            # Rows.
            ("onClicked: root.pick(row.index, true)", "onClicked: root.openRow(row.modelData)", "through pick()"),
            ("now - root.rowsAt < 400 || ", "", "that just came"),
            ("byMouse && now - root.movedAt < 400", "false", "that just came"),
            ("!row || root.rowsOld || ", "!row || ", "for older words"),
            ("root.picking || root.asked !== text || ", "root.picking || ", "the words it was found for"),
            # The list of failed requests.
            ("if (!root.misses || !sessionProc.running) return", "if (!sessionProc.running) return", "the list is on"),
            ("root.misses = false\n    root.lastApplied", "root.misses = true\n    root.lastApplied", "only the session says"),
            # The title of a window.
            ("textFormat: Text.PlainText\n          text: root.about", "text: root.about", "every text is plain text"),
        ):
            with self.subTest(new or old):
                self.assertIn(says, self.says(old=old, new=new))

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
        for folder in ("bin", "default/omarchy", "manual", "shell/Ui"):
            (self.omarchy / folder).mkdir(parents=True)
        self.program(self.omarchy / "bin/omarchy", f"cat '{self.omarchy}/commands.json'")
        self.program(self.binary, """case "$1" in policy) echo '{"rules": [], "routes": []}' ;; *) echo "ok   Omarchy commands found" ;; esac""")
        shutil.copy(root / "tests/fixtures/menu-4.6.1.jsonc", self.omarchy / "default/omarchy/omarchy-menu.jsonc")
        for line in (root / "src/data/manual.tsv").read_text().splitlines():
            if not line.startswith("#"):
                page = line.split("\t")[0].split("#")[0]
                (self.omarchy / "manual" / f"01-{page}.md").write_text("")
        self.window = self.omarchy / "shell/Ui/OverlayWindow.qml"
        self.window.write_text("""
  property bool shown: false
  property int shownLayer: WlrLayer.Overlay
  property int shownKeyboardFocus: WlrKeyboardFocus.Exclusive
  readonly property bool strictReady: geometryReady && scaleReady
  property bool contentRevealed: false
  function remap() {
""")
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

    def test_a_part_of_the_window_that_goes_is_missed(self):
        self.window.write_text(self.window.read_text().replace("function remap", "function again"))
        self.assertIn("FAIL OverlayWindow has no `remap`", self.says(self.commands))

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
