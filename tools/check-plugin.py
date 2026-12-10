#!/usr/bin/env python3
"""Checks the plugin folder without an Omarchy desktop.

The manifest must be valid and carry the same version as Cargo.toml. Every
string the QML asks for must exist in i18n/en.json, and the plugin id must be
the one the binary binds its key to.
"""
import json
import re
import sys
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

for file in sorted(plugin.rglob("*")):
    if file.is_symlink():
        problems.append(f"{file.relative_to(root)}: symlinks are not allowed in a plugin")

used = set()
for file in sorted(plugin.glob("*.qml")):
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
    if f'event.event === "{event}"' not in (plugin / "Makase.qml").read_text():
        problems.append(f"Makase.qml does not handle the `{event}` event the binary prints")

for line in problems:
    print("FAIL", line)
if problems:
    sys.exit(1)
print(f"plugin {manifest['id']} {manifest['version']} is consistent")
