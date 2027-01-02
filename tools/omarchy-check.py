#!/usr/bin/env python3
"""Says what a release of Omarchy lacks that Makase counts on.

    tools/omarchy-check.py <omarchy checkout> <makase binary>

The commands Makase may run, the commands it reads the desktop with, the menu
entries it opens, the pages of the manual it points to and the window that
plugin/ui/Kept.qml is made from. Omarchy moves these between releases. Needs
bash 5, jq and gawk, as Omarchy does. The binary needs no model.
"""
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

root = Path(__file__).resolve().parent.parent
omarchy, binary = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()

# What the files in `src` run to see how the desktop is set. A test compares the two.
READS = """
omarchy audio output sink
omarchy bar get
omarchy bar position
omarchy bar background
omarchy battery limit status
omarchy battery status
omarchy bluetooth power
omarchy brightness display
omarchy default browser
omarchy default editor
omarchy default terminal
omarchy display text size
omarchy dns
omarchy dock position
omarchy dock visibility
omarchy font current
omarchy font list
omarchy hw touchpad
omarchy hw touchscreen
omarchy hyprland corners
omarchy hyprland monitor scaling
omarchy hyprland toggle enabled
omarchy hyprland window transparency
omarchy hyprland workspace layout default
omarchy menu keybindings
omarchy menu summon
omarchy network band
omarchy network status
omarchy plugin list
omarchy reminder
omarchy reminder show
omarchy theme bg current
omarchy theme current
omarchy theme list
omarchy toggle enabled
omarchy toggle idle
omarchy toggle nightlight
omarchy version
""".split("\n")[1:-1]
# Entries of Omarchy 4.5 that 4.6 no longer has. Makase refuses them by name.
GONE = {
    "appearance.unlock",
    "setup.monitors",
    "setup.direct-boot",
    "install.service.chromium-account",
    "install.service.spotify",
    "update.config.plymouth",
    "update.password.drive",
    "update.password.user",
}

with tempfile.TemporaryDirectory() as home:
    env = {**os.environ, "HOME": home, "OMARCHY_PATH": str(omarchy), "PATH": f"{omarchy / 'bin'}:{os.environ['PATH']}"}
    for name in ("XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_STATE_HOME", "MAKASE_MODEL"):
        env.pop(name, None)

    def run(*command):
        return subprocess.run([str(part) for part in command], env=env, capture_output=True, text=True).stdout

    doctor = run(binary, "doctor")
    listed = json.loads(run(omarchy / "bin/omarchy", "commands", "--all", "--json"))["commands"]
    policy = json.loads(run(binary, "policy"))

problems = [line.removeprefix("FAIL ") for line in doctor.splitlines() if line.startswith("FAIL this Omarchy has no")]
if "Omarchy commands found" not in doctor:
    problems.append("Makase could not read the list of commands")

routes = {route: command for command in listed for route in [command["route"], *command.get("routes", []), *command.get("aliases", [])]}


def there(command):
    """A command of its own, or a word that a shorter one takes, as `omarchy bar` takes `position`."""
    before, _, word = command.rpartition(" ")
    return command in routes or word in re.findall(r"[\w-]+", routes.get(before, {}).get("args") or "")


problems += [f"`{command}`, which Makase reads the desktop with, is gone" for command in READS if not there(command)]

menu = set(re.findall(r'^\s*"([\w.-]+)"\s*:\s*\{', (omarchy / "default/omarchy/omarchy-menu.jsonc").read_text(), re.M))
moved = dict(re.findall(r'^    \("([\w.-]+)", "([\w.-]+)"\),$', (root / "src/menu.rs").read_text(), re.M))
for route, label, _ in policy["routes"]:
    if route not in GONE and route not in menu and moved.get(route) not in menu:
        problems.append(f"the menu entry {label}, `{route}`, is gone or has moved")

pages = {re.sub(r"^\d+-", "", path.stem) for path in (omarchy / "manual").glob("[0-9]*.md")}
known = {line.split("\t")[0].split("#")[0] for line in (root / "src/data/manual.tsv").read_text().splitlines() if not line.startswith("#")}
problems += [f"the manual page `{page}` is gone" for page in sorted(known - pages)]

window = (omarchy / "shell/Ui/OverlayWindow.qml").read_text()
for name in ("shown", "shownLayer", "shownKeyboardFocus", "strictReady", "contentRevealed", "remap"):
    if not re.search(rf"^  (readonly )?(property \w+|function) {name}\b", window, re.M):
        problems.append(f"OverlayWindow has no `{name}`, so the box makes a window of its own each time it opens")

for problem in problems:
    print(f"FAIL {problem}")
if not problems:
    print(f"ok   {len(policy['rules'])} commands, {len(READS)} readers, {len(policy['routes'])} menu entries and {len(known)} manual pages")
sys.exit(1 if problems else 0)
