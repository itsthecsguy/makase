#!/usr/bin/env python3
"""Checks the plugin folder without an Omarchy desktop.

The manifest must be valid and carry the same version as Cargo.toml. Every
string the QML asks for must exist in i18n/en.json, and the plugin id must be
the one the binary binds its key to.
"""
import json
import platform
import re
import subprocess
import sys
import tempfile
from pathlib import Path

root = Path(__file__).resolve().parent.parent
plugin = root / "plugin"
problems = []

manifest = json.loads((plugin / "manifest.json").read_text())
strings = json.loads((plugin / "i18n/en.json").read_text())
cargo = re.search(r'^version = "([^"]+)"', (root / "Cargo.toml").read_text(), re.M).group(1)
panel = re.search(r'pub const SELF_PANEL: &str = "([^"]+)"', (root / "src/bind.rs").read_text()).group(1)

if manifest.get("schemaVersion") != 1:
    problems.append("manifest.json: schemaVersion must be the number 1")
for field in ["id", "name", "version", "author", "description", "license", "kinds", "entryPoints"]:
    if not manifest.get(field):
        problems.append(f"manifest.json: `{field}` is missing")
if manifest.get("version") != cargo:
    problems.append(f"manifest.json says version {manifest.get('version')}, Cargo.toml says {cargo}")
if manifest.get("id") != panel:
    problems.append(f"manifest.json id is {manifest.get('id')}, the binary binds its key to {panel}")
if not re.fullmatch(r"[a-z0-9][a-z0-9._-]*", manifest.get("id", "")) or manifest.get("id", "").startswith("omarchy."):
    problems.append("manifest.json: the id must be lowercase, namespaced and outside omarchy.*")

entry_for = {"bar": "bar", "bar-widget": "barWidget", "menu": "menu", "overlay": "overlay", "panel": "panel", "service": "service"}
for kind in manifest.get("kinds", []):
    file = manifest.get("entryPoints", {}).get(entry_for.get(kind, kind))
    if not file or not (plugin / file).is_file():
        problems.append(f"manifest.json: kind `{kind}` has no entry point file")

launcher = plugin / "bin/makase"
if not launcher.is_file() or not launcher.read_text().startswith("#!/bin/sh\n") or not launcher.stat().st_mode & 0o111:
    problems.append("plugin/bin/makase must be an executable sh script, the one that starts the binary for this processor")

for file in sorted(plugin.rglob("*")):
    if file.is_symlink():
        problems.append(f"{file.relative_to(root)}: symlinks are not allowed in a plugin")

used = set()
for file in sorted(plugin.glob("ui/*.qml")):
    text = file.read_text()
    used |= set(re.findall(r'strings\.t\("([^"]+)"\)', text))
    # Keys picked at run time: strings.t(flag ? "a" : "b")
    for pair in re.findall(r'strings\.t\([^)"]*\? "([^"]+)" : "([^"]+)"\)', text):
        used |= set(pair)
    if panel not in text and file.name == "Makase.qml":
        problems.append(f"{file.name}: the plugin id {panel} is not in the file")
for key in sorted(used - set(strings)):
    problems.append(f"i18n/en.json: `{key}` is used in the QML but missing")
for key in sorted(set(strings) - used):
    problems.append(f"i18n/en.json: `{key}` is never used")

setup = (root / "src/setup.rs").read_text()
for event in re.findall(r'"event": "([a-z]+)"', setup + (root / "src/main.rs").read_text() + (root / "src/talk.rs").read_text()):
    if event in {"cli", "key", "removed"}:
        continue  # The text box has nothing to show for these.
    if f'event.event === "{event}"' not in (plugin / "ui/Makase.qml").read_text():
        problems.append(f"Makase.qml does not handle the `{event}` event the binary prints")

# The folder as it is published, where the QML sits in a folder named after a
# hash of its contents. See tools/publish-plugin.sh.
for file in sorted(plugin.glob("*.qml")):
    problems.append(f"{file.relative_to(root)}: QML belongs in plugin/ui")
with tempfile.TemporaryDirectory() as out:
    # Stand-ins for the two binaries. Each says which one it is and what it was given.
    stand_ins = {}
    for arch in ["x86_64", "aarch64"]:
        stand_ins[arch] = Path(out) / f"stand-in-{arch}"
        stand_ins[arch].write_text(f'#!/bin/sh\necho "{arch} $*"\n')
    built = Path(out) / "plugin"
    done = subprocess.run([root / "tools/publish-plugin.sh", "--dir", stand_ins["x86_64"], stand_ins["aarch64"], built], capture_output=True, text=True)
    if done.returncode != 0:
        problems.append(f"tools/publish-plugin.sh --dir failed: {done.stderr.strip()}")
    else:
        published = json.loads((built / "manifest.json").read_text())
        folders = set()
        for kind, file in published["entryPoints"].items():
            source = plugin / manifest["entryPoints"][kind]
            match = re.fullmatch(rf"(ui-[0-9a-f]{{8}})/{re.escape(source.name)}", file)
            if not match:
                problems.append(f"published manifest.json: `{kind}` points at {file}, outside a hashed folder")
            elif not (built / file).is_file() or (built / file).read_bytes() != source.read_bytes():
                problems.append(f"published manifest.json: {file} is not a copy of {source.name}")
            else:
                folders.add(match.group(1))
        if len(folders) > 1:
            problems.append(f"published manifest.json names more than one QML folder: {sorted(folders)}")
        if {k: v for k, v in published.items() if k != "entryPoints"} != {k: v for k, v in manifest.items() if k != "entryPoints"}:
            problems.append("published manifest.json differs from plugin/manifest.json in more than its entry points")
        extra = sorted(str(f.relative_to(built)) for f in built.rglob("*.qml") if str(f.relative_to(built)) not in published["entryPoints"].values())
        if extra:
            problems.append(f"published folder has QML files the manifest does not name: {', '.join(extra)}")
        for needed in ["bin/makase", "bin/x86_64/makase", "bin/aarch64/makase", "i18n/en.json", "LICENSE", "README.md"]:
            if not (built / needed).is_file():
                problems.append(f"published folder has no {needed}")
        # bin/makase starts the binary for this machine: called by its path as
        # the text box does, through a link as ~/.local/bin/makase is, and
        # through a link to a link.
        here = {"arm64": "aarch64"}.get(platform.machine(), platform.machine())
        if here in stand_ins and not problems:
            link = Path(out) / "link"
            link.symlink_to(built / "bin/makase")
            (Path(out) / "bin").mkdir()
            relative = Path(out) / "bin/makase"
            relative.symlink_to("../link")
            for how in [built / "bin/makase", link, relative]:
                ran = subprocess.run([how, "ask", "two words"], capture_output=True, text=True)
                if ran.returncode != 0 or ran.stdout != f"{here} ask two words\n":
                    problems.append(f"bin/makase run as {how.relative_to(out)} printed {ran.stdout!r} {ran.stderr!r}, not the {here} binary's output")
            (built / "bin" / here / "makase").unlink()
            ran = subprocess.run([link], capture_output=True, text=True)
            if ran.returncode != 126 or here not in ran.stderr:
                problems.append(f"bin/makase without a {here} binary exited {ran.returncode} with {ran.stderr!r}, not 126 and a message naming {here}")

for line in problems:
    print("FAIL", line)
if problems:
    sys.exit(1)
print(f"plugin {manifest['id']} {manifest['version']} is consistent")
