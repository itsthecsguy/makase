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
setup_source = (root / "src/setup.rs").read_text()
entry_marker = re.search(r'const ENTRY_MARKER: &str = "([^"]+)";', setup_source)
icon_marker = re.search(r'const ICON_MARKER: &str = "([^"]+)";', setup_source)
entry_marker = entry_marker.group(1) if entry_marker else ""
icon_marker = icon_marker.group(1) if icon_marker else ""
if not entry_marker:
    problems.append("src/setup.rs: `ENTRY_MARKER` is missing")
if not icon_marker:
    problems.append("src/setup.rs: `ICON_MARKER` is missing")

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

desktop = plugin / "makase.desktop"
if not desktop.is_file():
    problems.append("plugin/makase.desktop is missing")
else:
    lines = [line.rstrip("\r") for line in desktop.read_text().splitlines()]
    for needed in [
        "[Desktop Entry]",
        "Type=Application",
        "Terminal=false",
        f"Exec=omarchy-shell shell toggle {manifest.get('id')}",
        "Icon=makase",
    ]:
        if needed not in lines:
            problems.append(f"makase.desktop: `{needed}` is missing")
    if entry_marker and entry_marker not in lines:
        problems.append(f"makase.desktop: `{entry_marker}` is missing")
    for hidden in ["Hidden=true", "NoDisplay=true"]:
        if hidden in lines:
            problems.append(f"makase.desktop: `{hidden}` must not be set")

icon = plugin / "makase.svg"
if not icon.is_file() or not icon.read_text().strip():
    problems.append("plugin/makase.svg is missing or empty")
else:
    svg = icon.read_text()
    if not svg.startswith("<svg"):
        problems.append("plugin/makase.svg must start with <svg")
    if icon_marker and icon_marker not in svg:
        problems.append(f"plugin/makase.svg: ownership marker `{icon_marker}` is missing")
mark = root / "media/makase-mark.svg"
if mark.is_file() and icon.is_file() and mark.read_bytes() != icon.read_bytes():
    problems.append("plugin/makase.svg must match media/makase-mark.svg byte for byte")

for file in sorted(plugin.rglob("*")):
    if file.is_symlink():
        problems.append(f"{file.relative_to(root)}: symlinks are not allowed in a plugin")

used = set()
for file in sorted(plugin.glob("ui/*.qml")):
    text = file.read_text()
    # Every quoted word inside strings.t(...), so also strings.t(flag ? "a" : "b").
    for start in re.finditer(r"strings\.t\(", text):
        depth, at = 1, start.end()
        while depth:
            depth += {"(": 1, ")": -1}.get(text[at], 0)
            at += 1
        used |= set(re.findall(r'(?<!== )"([a-z][\w.]*)"', text[start.end() : at]))
    if panel not in text and file.name == "Makase.qml":
        problems.append(f"{file.name}: the plugin id {panel} is not in the file")
for key in sorted(used - set(strings)):
    problems.append(f"i18n/en.json: `{key}` is used in the QML but missing")
for key in sorted(set(strings) - used):
    problems.append(f"i18n/en.json: `{key}` is never used")

emitters = "".join(file.read_text() for file in sorted((root / "src").glob("*.rs")))
for event in re.findall(r'"event": "([a-z]+)"', emitters):
    if event in {"cli", "key", "removed", "launcher"}:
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
        named = set(published["entryPoints"].values())
        # A file that one of those loads by its name counts too.
        named |= {str(Path(file).parent / name) for file in named if (built / file).is_file() for name in re.findall(r'\bsource: "(\w+\.qml)"', (built / file).read_text())}
        extra = sorted(str(f.relative_to(built)) for f in built.rglob("*.qml") if str(f.relative_to(built)) not in named)
        if extra:
            problems.append(f"published folder has QML files that nothing loads: {', '.join(extra)}")
        missing = sorted(name for name in named if not (built / name).is_file())
        if missing:
            problems.append(f"published folder lacks QML files that are loaded: {', '.join(missing)}")
        for needed in ["bin/makase", "bin/x86_64/makase", "bin/aarch64/makase", "i18n/en.json", "LICENSE", "NOTICE", "README.md", "makase.desktop", "makase.svg"]:
            if not (built / needed).is_file():
                problems.append(f"published folder has no {needed}")
        for copied in ["makase.desktop", "makase.svg"]:
            if (plugin / copied).is_file() and (built / copied).is_file() and (built / copied).read_bytes() != (plugin / copied).read_bytes():
                problems.append(f"published {copied} is not a copy of plugin/{copied}")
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

# The text box talks to `makase session` in three places, and each has to
# match what src/session.rs reads and writes.
qml = (plugin / "ui/Makase.qml").read_text()
session = (root / "src/session.rs").read_text()
for op in re.findall(r'op: "([a-z]+)"', qml):
    if f'Some("{op}")' not in session:
        problems.append(f"Makase.qml sends the op `{op}`, which src/session.rs does not read")
for needed, why in [
    ('command: [root.binary, "session"]', "the text box must start `makase session`"),
    ("event.seq !== root.requestSeq", "the text box must drop an answer to an older request"),
    ('root.run(["apply", root.planId]', "apply must stay a process of its own"),
    ('root.run(["undo"]', "undo must stay a process of its own"),
]:
    if needed not in qml:
        problems.append(f"Makase.qml: {why}")

# Every way the box may write a command line, and every use of the names whose
# value ends up in one. A new one is added here by hand, once it is clear that
# no request can be in it.
COMMAND_LINES = [
    "function run(args,",
    'root.changing = args[0] === "apply" || args[0] === "undo"',
    'if (args[0] === "apply") root.lastApplied = args[1]',
    'if (args[0] === "undo" &&',
    "proc.command = [root.binary].concat(args)",
    'root.hidden = args[0] === "apply" && root.hides',
    'root.run(["ask"],',
    'root.run(["undo"],',
    'root.run(["apply", root.planId],',
    'root.planId = ""',
    'root.planId = String(event.id || "")',
    "function openRow(row) {",
    'root.run(["open", String(row.open)],',
    "root.openRow(root.found[root.chosen])",
    "root.openRow(row.modelData)",
    # What `run` was given while a change was still running, the request included.
    "property var queued: null",
    "root.queued = null",
    "root.queued = [args, busyText, say, doubt]",
    "root.queued === null",
    "if (root.queued) {",
    'if (root.queued[0][0] !== "undo" ||',
    "root.run(...root.queued)",
    'proc.command = [root.binary, "setup", "--model-only", "--json"]',
    'command: [root.binary, "session"]',
    'command: [root.binary, "setup", "--auto", "--json"]',
]
# Unless the listed text ends inside a statement, a name or a closing brace must
# follow, so that no `.concat(text)` can.
allowed = "(?:" + "|".join(map(re.escape, COMMAND_LINES)) + r")(?:(?<=[,{&|])|(?=\s*[\w}]))"
guarded = r"\b(?:run|command|exec|execDetached|openUrlExternally|root\.binary|args|arguments|queued|openRow)\b|\bplanId\s*\+?=(?!=)|\bproc\s*\["
quoted = r""""(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'"""
for file in sorted(plugin.glob("ui/*.qml")):
    code = re.sub(r"^\s*//[^\n\u2028\u2029]*", "", file.read_text(), flags=re.M)
    for line in code.split("\n"):
        # In these a line that starts with // can be code, and it was dropped above.
        if re.search(r"/\*|`|[\u2028\u2029]", line) or re.search("[\"']", re.sub(quoted, "", line)):
            problems.append(f"{file.name}: no block comment, template string or string over two lines, they can hide a command line from this check: {line.strip()}")
    for line in re.findall(rf".*(?:{guarded}).*", re.sub(allowed, "", code)):
        problems.append(f"{file.name}: a request must go to standard input, never into a command line. COMMAND_LINES in tools/check-plugin.py does not list this one: {line.strip()}")

# The preview asks for a plan while the request is being typed. It may only
# plan: apply and undo start from Enter, in `submit`, and nowhere else.
timer = re.search(r"Timer \{\s*id: previewTimer(.*?)\n  \}\n", qml, re.S)
if not timer:
    problems.append("Makase.qml: no previewTimer")
else:
    body = timer.group(1)
    for needed, why in [
        ("interval: 0", "the preview goes to the session at once, which knows how long it can wait"),
        ("text.length < 3", "the preview must not ask about one or two characters"),
        ("root.isUndo(text)", "the preview must never be asked to undo"),
        ("root.askSession(text, true)", "the preview must go to the session, marked as a preview"),
    ]:
        if needed not in body:
            problems.append(f"Makase.qml: {why}")
    if "root.run(" in body or "proc." in body.replace("sessionProc.", ""):
        problems.append("Makase.qml: the preview must not start a process")
for name in ("apply", "undo"):
    starts = [m.start() for m in re.finditer(r'root\.run\(\["%s"' % name, qml)]
    inside = re.search(r"\n  function submit\(\) \{.*?\n  \}\n", qml, re.S)
    if len(starts) != 1 or not inside or not inside.start() < starts[0] < inside.end():
        problems.append(f"Makase.qml: `{name}` must start in one place, from Enter in submit()")
if "if (root.previewing) {" not in qml or "root.planShownAt = Date.now()" not in qml:
    problems.append("Makase.qml: a preview's answer must be told apart from a request's")
# Enter is the only way into `submit`, and `submit` holds the three rules that
# keep a previewed plan from being applied unseen or for other words.
if qml.count("root.submit()") != 1 or "onAccepted: root.submit()" not in qml:
    problems.append("Makase.qml: submit() must be called from Enter and from nowhere else")
submit = re.search(r"\n  function submit\(\) \{(.*?)\n  \}\n", qml, re.S)
for needed, why in [
    ('root.previewForText !== "" && root.previewForText !== text', "a previewed plan for other words than the box holds must be dropped on Enter"),
    ("const unread = now - root.planShownAt < 400", "a plan that just appeared must take another Enter"),
    ("if (unread || root.risky && (first || sinceEnter < 400)) return", "a risky plan must take a second Enter that is not a double tap"),
]:
    if not submit or needed not in submit.group(1):
        problems.append(f"Makase.qml: {why}")
if "if (event.isAutoRepeat && (event.key === Qt.Key_Return || event.key === Qt.Key_Enter)) event.accepted = true" not in qml:
    problems.append("Makase.qml: a held Enter must count once")
answer = re.search(r"\n    if \(root\.previewing\) \{(.*?)\n    \}\n    root\.handle\(line\)", qml, re.S)
if not answer or "root.previewForText !== input.text.trim()" not in answer.group(1) or "submit" in answer.group(1) or "root.run(" in answer.group(1):
    problems.append("Makase.qml: a preview's answer is shown only for the words in the box, and applies nothing")
edited = re.search(r"onTextEdited: \{(.*?)\n          \}", qml, re.S)
for needed in ("root.cancelWait()", "root.forgetPreview()", "root.reset()"):
    if not edited or needed not in edited.group(1):
        problems.append(f"Makase.qml: editing the text must call {needed}, so a plan for the old text cannot be applied")

for line in problems:
    print("FAIL", line)
if problems:
    sys.exit(1)
print(f"plugin {manifest['id']} {manifest['version']} is consistent")
