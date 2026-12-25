#!/usr/bin/env python3
"""Runs tools/publish-plugin.sh against local repositories. No network.

    python3 tests/tools/test_publish.py

`gh` is a stand-in that copies files, and git is told to find both GitHub
repositories in a scratch folder.
"""
import hashlib
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

root = Path(__file__).resolve().parent.parent.parent
VERSION = "9.8.7"
GH = """#!/usr/bin/env bash
set -e
case "$1 $2" in
  "repo clone") git clone -q "$HUB/$(basename "$3")" "$4" 2> /dev/null ;;
  "release download") mkdir -p "$7"; cp "$HUB/release"/* "$7" ;;
  *) echo "gh $*" >&2; exit 9 ;;
esac
"""


class Publish(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.hub = Path(scratch.name).resolve()
        self.source, self.plugin = self.hub / "checkout", self.hub / "omarchy-makase"
        (self.hub / "bin").mkdir()
        (self.hub / "bin/gh").write_text(GH)
        (self.hub / "bin/gh").chmod(0o755)
        (self.hub / "gitconfig").write_text(
            f'[user]\nname = x\nemail = x@example.com\n[init]\ndefaultBranch = main\n[url "{self.hub}/"]\ninsteadOf = https://github.com/itsthecsguy/\n'
        )
        self.env = {**os.environ, "HUB": str(self.hub), "PATH": f"{self.hub / 'bin'}:{os.environ['PATH']}", "GIT_CONFIG_GLOBAL": str(self.hub / "gitconfig"), "GIT_CONFIG_NOSYSTEM": "1"}

        # The source repository, with a release out and its tag on GitHub.
        shutil.copytree(root / "plugin", self.source / "plugin")
        for name in ("LICENSE", "NOTICE", "tools/publish-plugin.sh", "media/preview.png"):
            (self.source / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(root / name, self.source / name)
        self.manifest = self.source / "plugin/manifest.json"
        self.at_version(VERSION)
        self.qml = self.source / "plugin/ui/Makase.qml"
        self.git(self.source, "init", "-q")
        self.commit("release")
        self.git(self.source, "tag", f"v{VERSION}")
        self.git(self.hub, "clone", "-q", "--bare", str(self.source), str(self.hub / "makase"))
        (self.hub / "release").mkdir()
        for arch in ("x86_64", "aarch64"):
            name = f"makase-{arch}-linux"
            (self.hub / "release" / name).write_text(f"the {arch} binary")
            digest = hashlib.sha256(f"the {arch} binary".encode()).hexdigest()
            (self.hub / "release" / f"{name}.sha256").write_text(f"{digest}  {name}\n")

        # The plugin repository, with an older release on its default branch.
        self.git(self.hub, "init", "-q", "--bare", str(self.plugin))
        first = self.hub / "first"
        self.git(self.hub, "clone", "-q", str(self.plugin), str(first))
        (first / "README.md").write_text("older\n")
        self.git(first, "add", "-A")
        self.git(first, "commit", "-q", "-m", "Makase 9.8.6")
        self.git(first, "push", "-q", "origin", "HEAD:main")

    def git(self, where, *args):
        return subprocess.run(["git", "-C", str(where), *args], env=self.env, check=True, capture_output=True, text=True).stdout.strip()

    def commit(self, message):
        self.git(self.source, "add", "-A")
        self.git(self.source, "commit", "-q", "-m", message)

    def at_version(self, version):
        text = self.manifest.read_text()
        now = text.split('"version": "')[1].split('"')[0]
        self.manifest.write_text(text.replace(f'"version": "{now}"', f'"version": "{version}"'))

    def publish(self, *args, ok=True):
        run = subprocess.run([str(self.source / "tools/publish-plugin.sh"), *map(str, args)], env=self.env, capture_output=True, text=True)
        self.assertEqual(run.returncode == 0, ok, run.stdout + run.stderr)
        return run.stdout + run.stderr

    def published(self, branch):
        """The text box, the manifest and the strings on a branch of the plugin repository."""
        names = self.git(self.plugin, "ls-tree", "-r", "--name-only", branch).split("\n")
        return "\n".join(self.git(self.plugin, "show", f"{branch}:{name}") for name in names if name.endswith((".qml", ".json")))

    def binaries(self):
        return [self.hub / f"release/makase-{arch}-linux" for arch in ("x86_64", "aarch64")]

    def subject(self, branch):
        return self.git(self.plugin, "log", "-1", "--format=%s", branch)

    def test_only_what_the_release_holds_is_published(self):
        released = self.qml.read_text()

        def a_line():
            self.qml.write_text(released + "// not released\n")

        def a_file():
            self.qml.write_text(released)
            (self.qml.parent / "Extra.qml").write_text("// not released\n")

        def a_commit():
            a_line()
            self.commit("work on the next release")

        def a_version():
            self.at_version("9.9.0")
            self.commit("the next version")

        for change in (a_line, a_file, a_commit, a_version):
            change()
            for mode, branch in (("--candidate", f"candidate-{VERSION}"), ("--push", "main")):
                with self.subTest(change.__name__, mode=mode):
                    before = self.git(self.plugin, "rev-parse", "main")
                    self.publish(mode, VERSION)
                    text = self.published(branch)
                    self.assertNotIn("not released", text)
                    self.assertIn(f'"version": "{VERSION}"', text)
                    self.assertEqual(self.subject(branch), f"Makase {VERSION}")
                    # Back to the older release for the next round.
                    self.git(self.plugin, "update-ref", "refs/heads/main", before)
                    subprocess.run(["git", "-C", str(self.plugin), "tag", "-d", f"v{VERSION}"], env=self.env, capture_output=True)

    def test_a_release_that_is_not_there_is_refused(self):
        self.publish("--candidate", "9.9.9", ok=False)
        self.at_version("9.9.9")
        self.publish("--candidate", "9.9.9", ok=False)
        self.publish("--push", "9.9.9", ok=False)
        self.assertEqual(self.subject("main"), "Makase 9.8.6")

    def test_a_preview_holds_the_commit_it_names(self):
        self.qml.write_text(self.qml.read_text() + "// not committed\n")
        self.publish("--preview", VERSION, *self.binaries())
        self.assertNotIn("not committed", self.published(f"candidate-{VERSION}"))
        self.commit("a fix")
        self.publish("--preview", VERSION, *self.binaries())
        self.assertIn("not committed", self.published(f"candidate-{VERSION}"))

    def test_a_wrong_version_is_said_with_the_commit_that_has_it(self):
        self.at_version("9.9.0")
        said = self.publish("--preview", "9.9.0", *self.binaries(), ok=False)
        self.assertIn(f"is not at 9.9.0 in the commit checked out here, {self.git(self.source, 'rev-parse', '--short', 'HEAD')}", said)
        self.assertIn("not committed", said)
        self.git(self.hub / "makase", "tag", "v9.9.0", f"v{VERSION}")
        for mode in ("--candidate", "--push"):
            self.assertIn("is not at 9.9.0 in the tag v9.9.0 on GitHub", self.publish(mode, "9.9.0", ok=False))
        self.assertEqual(self.subject("main"), "Makase 9.8.6")

    def test_a_candidate_like_its_preview_can_be_promoted(self):
        branch = f"candidate-{VERSION}"
        self.publish("--preview", VERSION, *self.binaries())
        self.publish("--promote", VERSION, ok=False)
        preview = self.git(self.plugin, "rev-parse", branch)
        self.publish("--candidate", VERSION, branch)
        self.assertEqual(self.git(self.plugin, "rev-parse", f"{branch}^"), preview, "a machine on the preview can update to it")
        # Again, with nothing left to do.
        head = self.git(self.plugin, "rev-parse", branch)
        self.assertIn("already has", self.publish("--candidate", VERSION, branch))
        self.assertEqual(self.git(self.plugin, "rev-parse", branch), head)
        self.publish("--promote", VERSION)
        self.assertEqual(self.git(self.plugin, "rev-parse", "main"), head)
        self.assertEqual(self.git(self.plugin, "rev-parse", f"v{VERSION}"), head)
        for mode in ("--candidate", "--push"):
            self.assertIn("already has", self.publish(mode, VERSION))
        self.assertEqual(self.git(self.plugin, "rev-parse", "main"), head)

    def test_a_folder_from_the_checkout_still_holds_what_is_in_it(self):
        self.qml.write_text(self.qml.read_text() + "// not committed\n")
        self.publish("--dir", *self.binaries(), self.hub / "folder")
        self.assertIn("not committed", next((self.hub / "folder").glob("ui-*/Makase.qml")).read_text())
        self.publish("--archive", *self.binaries(), self.hub / "folder.tar.gz")
        self.assertTrue((self.hub / "folder.tar.gz").is_file())


if __name__ == "__main__":
    unittest.main()
