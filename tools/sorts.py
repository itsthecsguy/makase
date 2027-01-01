#!/usr/bin/env python3
"""Writes the list of commands Omarchy ships behind its keys and menu entries.

    tools/sorts.py <folder> > src/data/sorts.tsv
    tools/sorts.py --check

The folder holds a checkout of each release of Omarchy named in RELEASES, in a
folder with the name of its tag. It needs `lua`. `--check` needs neither. It
holds the file against the rules below and against the menus in tests/fixtures.

Each line has the place, the sort, the card that does the same or `-`, the label
and the command. The sort goes by the command and never by the label. Nobody ran
all of these commands. Each rule is what reading the command says.

    one     undo reverses it, or nothing is lost
    opens   a menu, a panel or a picker
    second  it cuts something off, installs something or asks for a password
    loses   work can be lost
    never   it cannot run from the box
"""
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

RELEASES = {
    "v4.5.0": "ac2690cd7be4f47e4a255f5e2e78d904d436b068",
    "v4.6.0": "1b37ae97a9c2f52ed8ad156182f6b6505175d10e",
    "v4.6.1": "9cf54d3968224fa84cb3e8e8c326b62a0f6f4a6c",
    "v4.6.2": "ce72105dcd52e2708d291c824a55683700d11928",
    "v4.6.3": "470ba00c2fc246eaa5903863d9a81c48225687e1",
}
ROOT = Path(__file__).resolve().parent.parent
FILE = ROOT / "src/data/sorts.tsv"
MENUS = ["tests/fixtures/menu-4.5.0.jsonc", "tests/fixtures/menu-4.6.1.jsonc"]
TERMINAL = "omarchy-launch-floating-terminal-with-presentation "

# The first rule that fits the whole command counts. A command in a terminal
# window goes by what runs in it. One that no rule fits stops the script.
RULES = [
    # No command that could be read, a key that is held, or one for an app.
    ("never", r""),
    ("never", r"hl\.dsp\.window\.(drag|resize)\(\)"),
    ("never", r"SHIFT ALT,[LD],"),
    ("never", r"omarchy-dictation (start|stop)"),
    ("never", r"omarchy-snapshot .*|omarchy-system-factory-reset|omarchy-setup-direct-boot"),
    ("never", r"omarchy-(setup|remove)-security-.*|omarchy-sudo-passwordless"),
    ("never", r"omarchy-drive-password.*|passwd|omarchy-region-set .*|omarchy-channel-set .*"),
    # What is open or saved goes.
    ("loses", r"hl\.dsp\.window\.close\(\)|omarchy-hyprland-window-close-all"),
    ("loses", r"omarchy-system (logout|reboot|firmware|shutdown)"),
    ("loses", r"omarchy-branding-(about|screensaver) .*|omarchy-reminder clear"),
    ("loses", r"omarchy-menu-plugin remove|omarchy-(theme|icons|webapp|tui)-remove|omarchy-games-vibes-remove"),
    ("loses", r"omarchy-remove-.*|omarchy-windows-vm remove|echo .*omarchy-(pkg|npm|mise)[a-z-]*(drop|remove).*"),
    ("loses", r"xdg-terminal-exec .* omarchy-pkg-remove|omarchy-(pkg|npm|mise)[a-z-]*(drop|remove).*"),
    ("loses", r"omarchy-restart-browser|omarchy-refresh-.*"),
    # It installs something, or takes a part away for a while.
    ("second", r"systemctl (suspend|hibernate)|eject|omarchy-dns .*|omarchy-restart-.*"),
    ("second", r"omarchy-hyprland-monitor-internal(-mirror)? toggle|omarchy-(device-gpu|toggle)-hybrid(-gpu)?"),
    ("second", r"omarchy-(device|toggle)-touch(pad|screen)( off)?|omarchy-menu-plugin (enable|disable|clone)"),
    ("second", r"omarchy-plugin-add|omarchy-setup-(git|hostname)|omarchy-default-(browser|dictation|terminal|editor|agent) .*"),
    ("second", r"omarchy-install-.*|omarchy-(theme|theme-bg|icons|webapp|tui|games-vibes|games-retro)-install"),
    ("second", r"omarchy-pkg-add-curated .*|xdg-terminal-exec .* omarchy-pkg(-aur)?-install|omarchy-windows-vm install"),
    ("second", r"echo .*omarchy-pkg-add.*|if omarchy-cmd-present [^;]*; then ollama_pkg=.* omarchy-install-app Ollama .*"),
    ("second", r"omarchy-update(-firmware|-time)?|omarchy-(theme|icons|games-vibes)-update"),
    ("second", r"unlock=\$\(omarchy-plymouth-switcher\);.*"),
    # Menus, panels and pickers.
    ("opens", r'hl\.dsp\.global\("omarchy:(menu|panel|panelAt)\.[a-z0-9.:-]+"\)'),
    ("opens", r'hl\.dsp\.global\("omarchy:ipc\.(omarchy\.dock\.apps|notifications\.(keyboard|showHistory))"\)'),
    ("opens", r"omarchy-shell (omarchy\.dock apps|shell summon [a-z.-]+( '\{[a-z\":-]+\}')?)"),
    ("opens", r"omarchy-shell (-q shell togglePanelAt right [1-9]|'notifications' 'keyboard')"),
    ("opens", r"omarchy-menu-(keybindings|tmux-keybindings|herdr-keybindings|emoji|region-formats|timezone|share [a-z]+)"),
    ("opens", r"icons=\$\(omarchy-icons-switcher\); \[\[ -n \$icons \]\] && omarchy-icons-set \"\$icons\""),
    ("opens", r"background=\$\(omarchy-theme-bg-switcher\); \[\[ -n \$background \]\] && omarchy-theme-bg-set \"\$background\""),
    ("opens", r"omarchy-reminder -i|omarchy-agent --pick|omarchy-setup-(keyboard|input)"),
    # Windows, workspaces and screens.
    ("one", r"hl\.dsp\.(focus|layout|group\.[a-z]+|workspace\.toggle_special)\([^()]*\)"),
    ("one", r"hl\.dsp\.window\.(fullscreen|float|swap|move|resize|cycle_next|bring_to_top|alter_zorder|pseudo)\([^()]*\)"),
    ("one", r"o\.workspaces\.(focus|move_window|move_to_monitor|move_window_to_monitor)\([^()]*\)"),
    ("one", r"omarchy-hyprland-window-(pop|minimize|transparency-toggle|gaps-toggle|tiled-fullscreen-toggle)"),
    ("one", r"omarchy-hyprland-window-(single-square-aspect-toggle|width (save|restore)|transparency [a-z]+)"),
    ("one", r"omarchy-hyprland-(corners [a-z]+|workspace-layout-(toggle( back)?|default [a-z]+)|monitor-scaling (up|down))"),
    # Sound, light and the rest of the desktop.
    ("one", r'hl\.dsp\.global\("omarchy:(audio|brightness)\.[a-z-]+"\)'),
    ("one", r'hl\.dsp\.global\("omarchy:ipc\.(media|notifications)\.[a-zA-Z]+"\)'),
    ("one", r"omarchy-(audio-(output|input|source)-[a-z]+( [+-]1)?|brightness-(display|keyboard) [a-z0-9%+-]+)"),
    ("one", r"omarchy-toggle-(bar|idle|animations|notification-silencing|nightlight|screensaver|crash-capture|fullscreen-desktop)"),
    ("one", r"omarchy-(bar (background|position|set)|dock (visibility|background|position|autohide)) .*"),
    ("one", r"omarchy-shell (omarchy\.power togglePercentage|media [a-zA-Z]+)"),
    ("one", r"omarchy-(device|toggle)-touch(pad|screen) on|dell-xps-touchpad-haptics set [a-z]+"),
    ("one", r"omarchy-(notification-(weather|time|battery)|reminder show|input-method cycle( back)?|dictation toggle)"),
    ("one", r"omarchy-(system-lock|launch-screensaver force|launch-about|transcode)"),
    # Pictures of the screen, and apps.
    ("one", r"omarchy-capture-(screenshot|text|qr|webcam-resize [a-z]+|screenrecording.*)|pkill hyprpicker \|\| hyprpicker -a"),
    ("one", r"omarchy-launch-(terminal|browser|files|editor|config-editor|manual|nautilus|spotify|signal|1password|discord-community).*"),
    ("one", r"omarchy-launch-(webapp|tui|or-focus|or-focus-webapp|or-focus-tui) '[^']*'( '[^']*')?"),
    ("one", r"uwsm-app -- [a-z0-9.-]+|omacalc"),
]

# The cards that do just what a command does. A command that goes back and forth
# has none, and neither has one that a card can only do with a number.
CARDS = {
    'hl.dsp.global("omarchy:menu.learn.keybindings")': "keys.show",
    "omarchy-menu-keybindings": "keys.show",
    "omarchy-shell shell summon omarchy.menu '{\"mode\":\"keybindings\"}'": "keys.show",
    'hl.dsp.global("omarchy:panel.omarchy.clipboard")': "panel.clipboard",
    'hl.dsp.global("omarchy:panel.omarchy.emojis")': "panel.emoji",
    "omarchy-menu-emoji": "panel.emoji",
    'hl.dsp.global("omarchy:panel.omarchy.audio")': "panel.sound",
    'hl.dsp.global("omarchy:panel.omarchy.bluetooth")': "panel.bluetooth",
    'hl.dsp.global("omarchy:panel.omarchy.monitor")': "panel.screen",
    'hl.dsp.global("omarchy:panel.omarchy.network")': "panel.wifi",
    'hl.dsp.global("omarchy:panel.omarchy.power")': "panel.power",
    'hl.dsp.global("omarchy:panel.omarchy.clock")': "panel.calendar",
    'hl.dsp.global("omarchy:ipc.media.next")': "media.next",
    'hl.dsp.global("omarchy:ipc.media.previous")': "media.prev",
    'hl.dsp.global("omarchy:audio.raise")': "sound.up",
    'hl.dsp.global("omarchy:audio.lower")': "sound.down",
    'hl.dsp.global("omarchy:brightness.raise")': "light.up",
    'hl.dsp.global("omarchy:brightness.lower")': "light.down",
    "hl.dsp.window.close()": "window.close",
    'hl.dsp.window.swap({ direction = "l" })': "window.left",
    'hl.dsp.window.swap({ direction = "r" })': "window.right",
    'hl.dsp.window.swap({ direction = "u" })': "window.up",
    'hl.dsp.window.swap({ direction = "d" })': "window.down",
    'hl.dsp.focus({ workspace = "m+1" })': "ws.next",
    'hl.dsp.focus({ workspace = "m-1" })': "ws.prev",
    'hl.dsp.focus({ workspace = "previous_per_monitor" })': "ws.last",
    'hl.dsp.focus({ monitor = "+1" })': "screen.next",
    "omarchy-hyprland-window-minimize": "window.min",
    "omarchy-hyprland-workspace-layout-toggle": "ws.layout",
    "omarchy-hyprland-corners sharp": "corners.sharp",
    "omarchy-hyprland-corners rounded": "corners.round",
    "omarchy-hyprland-window-transparency transparent": "glass.on",
    "omarchy-hyprland-window-transparency opaque": "glass.off",
    "omarchy-dock autohide on": "dock.hide",
    "omarchy-dock autohide off": "dock.show",
    "omarchy-audio-output-switch": "sound.next",
    "omarchy-brightness-keyboard up": "keylight.up",
    "omarchy-brightness-keyboard down": "keylight.down",
    "omarchy-device-touchpad on": "touchpad.on",
    "omarchy-device-touchpad off": "touchpad.off",
    "omarchy-system-lock": "lock",
    "systemctl suspend": "sleep",
    "omarchy-system logout": "logout",
    "omarchy-system reboot": "restart",
    "omarchy-system shutdown": "shutdown",
    "omarchy-launch-screensaver force": "saver.start",
    "omarchy-capture-text": "read.text",
    "pkill hyprpicker || hyprpicker -a": "pick.color",
    "omarchy-capture-screenrecording --stop-recording": "record.stop",
    "omarchy-reminder show": "reminders.show",
    "omarchy-reminder clear": "reminders.clear",
    TERMINAL + "omarchy-restart-wifi": "wifi.restart",
    TERMINAL + "omarchy-restart-audio": "sound.restart",
    TERMINAL + "omarchy-restart-bluetooth": "bluetooth.restart",
    "omarchy-dictation toggle": "dictation",
    "omarchy-launch-terminal": "open.terminal",
    "omarchy-launch-browser": "open.browser",
    "omarchy-launch-browser --private": "open.private",
    "omarchy-launch-files": "open.files",
    "omarchy-launch-nautilus": "open.files",
    "omarchy-launch-editor": "open.editor",
    "omarchy-launch-spotify": "open.music",
    "omarchy-launch-tui 'btop'": "open.activity",
}

# Loads Omarchy's own bindings with every app there and nothing run. The scan
# that comes after it is the one in Omarchy's `omarchy-menu-keybindings`.
CONFIG = """
dofile(os.getenv("OMARCHY_PATH") .. "/default/hypr/bootstrap.lua")
require("default.hypr.helpers")
io.popen = function() return nil end
os.execute, os.remove = io.popen, io.popen
o.cmd_present = function() return true end
o.cmd_missing = function() return false end
local open = io.open
io.open = function(path, mode)
  if mode and mode ~= "r" then return nil end
  if path:match("/omarchy/defaults/dictation$") then
    return { read = function() return "voxtype" end, close = function() end }
  end
  return open(path, mode)
end
require("default.hypr.omarchy")
"""


def sort_of(command):
    inside = command.removeprefix(TERMINAL)
    if inside != command and re.fullmatch(r"'[^']*'", inside):
        inside = inside[1:-1]
    for sort, rule in RULES:
        if re.fullmatch(rule, inside):
            return sort
    return None


def menu(text):
    """The entries that run something, read as Omarchy's MenuModel.js does."""
    text = re.sub(r"(?m)^\s*//[^\n]*(\n|$)", "", text)
    found = json.loads(re.sub(r",(\s*[}\]])", r"\1", text))
    return [(entry["label"], entry["action"]) for entry in found.get("items", found).values() if entry.get("action")]


def keys(omarchy, region):
    script = (omarchy / "bin/omarchy-menu-keybindings").read_text()
    scan = re.search(r"<<'LUA'\n(.*?)\nLUA\n", script, re.S)[1]
    with tempfile.TemporaryDirectory() as home:
        hypr = Path(home) / ".config/hypr"
        hypr.mkdir(parents=True)
        (hypr / "hyprland.lua").write_text(CONFIG)
        (Path(home) / "region").write_text(region + "\n")
        env = {"HOME": home, "PATH": os.environ["PATH"], "OMARCHY_PATH": str(omarchy), "OMARCHY_REGION_FILE": f"{home}/region", "DEBUG": "1"}
        ran = subprocess.run(["lua", "-E", "-"], input=scan, env=env, capture_output=True, text=True, check=True)
    if ran.stderr:
        sys.exit(ran.stderr)
    for line in ran.stdout.splitlines():
        _, label, _, _, command = line.split("\t")
        yield label, command.replace("~/.local/share/omarchy/bin/", "")
    # Omarchy's script adds these two by itself.
    yield "Copy URL from Web App", "SHIFT ALT,L,"
    yield "Download Video from Web App", "SHIFT ALT,D,"


def line(place, label, command):
    sort = sort_of(command)
    if sort is None:
        sys.exit(f"no rule for {label}: {command}")
    if any("\t" in part or "\n" in part for part in (label, command)):
        sys.exit(f"a tab or a line break in {label}: {command}")
    return "\t".join([place, sort, CARDS.get(command, "-"), label, command])


def write(folder):
    lines = set()
    for tag, commit in RELEASES.items():
        omarchy = Path(folder).resolve() / tag
        head = subprocess.run(["git", "-C", omarchy, "rev-parse", "HEAD"], capture_output=True, text=True, check=True).stdout.strip()
        if head != commit:
            sys.exit(f"{tag} is at {head} and not at {commit}")
        for region in ("global", "cn"):
            lines |= {line("key", *key) for key in keys(omarchy, region)}
        lines |= {line("menu", *entry) for entry in menu((omarchy / "default/omarchy/omarchy-menu.jsonc").read_text())}
    print("# The commands behind the keys and menu entries of Omarchy, by tools/sorts.py.")
    print(f"# Releases: {' '.join(RELEASES)}. Columns: place, sort, card, label, command.")
    print("\n".join(sorted(lines)))


def check():
    lines = [line for line in FILE.read_text().splitlines() if not line.startswith("#")]
    if lines != sorted(set(lines)):
        sys.exit("the lines are not in order, or one is there twice")
    there = set()
    for text in lines:
        place, _, _, label, command = text.split("\t")
        if place not in ("key", "menu") or text != line(place, label, command):
            sys.exit(f"the rules give something else for: {text}")
        there.add((place, label, command))
    for path in MENUS:
        for entry in menu((ROOT / path).read_text()):
            if ("menu", *entry) not in there:
                sys.exit(f"{path} has an entry that is not in the list: {entry}")
    print(f"{len(lines)} commands, as the rules say")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    check() if sys.argv[1] == "--check" else write(sys.argv[1])
