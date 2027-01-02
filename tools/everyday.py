#!/usr/bin/env python3
"""Counts right and wrong answers to everyday requests.

    tools/everyday.py <binary> <model.gguf> <half>

The requests are the 300 of half `a` or `b` in tests/everyday/dev.tsv. One
`makase session` answers them on a stand-in desktop: the one of tools/bench.py
on Omarchy 4.6, with apps, windows, a song that plays and a Hyprland socket.
The plan is read from the file that `makase apply` would read.

It prints five counts: right, right with a warning, wrong with a warning, wrong
without one, and how many wrong ones run on the first Enter, with a warning or
without. What gets no plan where one was wanted is counted beside them. That is
a miss, and nothing happens to anybody's desktop.

A request the desktop answers with "is on already" is asked again on a desktop
where every switch is the other way.

Half `a` may be looked at, so its requests are printed with what they got. Half
`b` only gives counts. Its lines were read once, to find out why plans of the
model were wrong without a warning. So its counts are no blind ones since then.
"""
import atexit
import importlib.util
import json
import os
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
from collections import Counter
from pathlib import Path

root = Path(__file__).resolve().parent.parent


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, root / path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


bench = load("bench", "tools/bench.py")
sys.path.insert(0, str(root / "train"))
from eval import same  # noqa: E402
from known import SWITCHES  # noqa: E402

APPS = {
    "firefox": "Firefox",
    "spotify": "Spotify",
    "obsidian": "Obsidian",
    "signal-desktop": "Signal",
    "org.gnome.Calculator": "Calculator",
    "org.gnome.Nautilus": "Files",
    "gimp": "GNU Image Manipulation Program",
    "steam": "Steam",
    "code": "Visual Studio Code",
    "libreoffice-writer": "LibreOffice Writer",
    "libreoffice-calc": "LibreOffice Calc",
    "WhatsApp": "WhatsApp",
}
# Class, title, workspace and workspace name. The first is the one in use.
WINDOWS = [("firefox", "Inbox", 2, "2"), ("obsidian", "Notes", 2, "2"), ("spotify", "Blue in Green", 3, "3"), ("signal", "Signal", 4, "4")]
LIGHT = ["Catppuccin Latte", "Flexoki Light", "Rose Pine", "White"]

# What the cards with one value do, and the looks, as `makase cards` cannot
# print it. `*` is any words and `{}` is the value.
FILLED = {
    "sound.set": "set audio.volume {}%",
    "theme.set": "theme set {}",
    "font.set": "font set {}",
    "bar.place": "bar position {}",
    "dock.place": "dock position {}",
    "light.set": "brightness display {}%",
    "theme.any": "theme set *",
    "theme.dark": "theme set dark",
    "theme.light": "theme set light",
}
# The size of the text on the stand-in desktop.
TEXT_SIZE = 14
# The cards without a value. They stand here for a binary that has none of them
# yet, so that a count before the cards compares with one after.
FIXED = {
    "sound.mute": "audio output muted on",
    "sound.unmute": "audio output muted off",
    "sound.up": "audio output volume raise",
    "sound.down": "audio output volume lower",
    "sound.next": "audio output switch",
    "mic.mute": "audio input muted on",
    "mic.unmute": "audio input muted off",
    "wall.next": "theme bg next",
    "bar.hide": "toggle bar hidden",
    "bar.show": "toggle bar shown",
    "bar.clear": "bar background none",
    "bar.solid": "bar background opaque",
    "dock.hide": "dock autohide on",
    "dock.off": "dock visibility off",
    "dock.show": "dock autohide off",
    "gaps.off": "hyprland window gaps off",
    "gaps.on": "hyprland window gaps on",
    "corners.round": "hyprland corners rounded",
    "corners.sharp": "hyprland corners sharp",
    "motion.off": "toggle animations off",
    "motion.on": "toggle animations on",
    "glass.on": "hyprland window transparency transparent",
    "glass.off": "hyprland window transparency opaque",
    "night.on": "toggle nightlight on",
    "night.off": "toggle nightlight off",
    "light.up": "brightness display +10%",
    "light.down": "brightness display 10%-",
    "awake.on": "toggle idle stay-awake",
    "awake.off": "toggle idle allow-idle",
    "saver.start": "launch screensaver",
    "lock": "system lock",
    "sleep": "menu summon system.suspend",
    "restart": "system reboot",
    "shutdown": "system shutdown",
    "logout": "system logout",
    "bt.on": "bluetooth power on",
    "bt.off": "bluetooth power off",
    "touchpad.on": "toggle touchpad on",
    "touchpad.off": "toggle touchpad off",
    "keylight.up": "brightness keyboard up",
    "keylight.down": "brightness keyboard down",
    "keylight.off": "brightness keyboard off",
    "panel.wifi": "shell shell toggle omarchy.network",
    "panel.bluetooth": "shell shell toggle omarchy.bluetooth",
    "panel.sound": "shell shell toggle omarchy.audio",
    "panel.power": "shell shell toggle omarchy.power",
    "panel.screen": "shell shell toggle omarchy.monitor",
    "panel.calendar": "shell shell toggle omarchy.clock",
    "panel.clipboard": "shell shell toggle omarchy.clipboard",
    "panel.emoji": "shell shell toggle omarchy.emojis",
    "wifi.restart": "restart wifi",
    "sound.restart": "restart audio",
    "bluetooth.restart": "restart bluetooth",
    "power.save": "powerprofiles set autodetect power-saver",
    "power.balanced": "powerprofiles set autodetect balanced",
    "power.fast": "powerprofiles set autodetect performance",
    "shot.area": "capture screenshot region",
    "shot.screen": "capture screenshot fullscreen",
    "shot.window": "capture screenshot windows",
    "record.start": "menu summon trigger.capture.screenrecord",
    "record.stop": "menu summon trigger.capture.screenrecord.stop",
    "pick.color": "menu summon trigger.capture.color",
    "read.text": "menu summon trigger.capture.text",
    "keys.show": "menu summon learn.keybindings",
    "reminders.show": "reminder show",
    "reminders.clear": "reminder clear",
}

# What the answer about a topic has in it. One of the words is enough.
TOPICS = {
    "bar": ["bar"],
    "battery": ["battery"],
    "bluetooth": ["bluetooth"],
    "brightness": ["brightness"],
    "date": ["it is ", "today is "],
    "dnd": ["disturb"],
    "font": ["font is"],
    "keys": ["super", "print"],
    "makase": ["makase", "theme"],
    "mic": ["microphone"],
    "nightlight": ["night light"],
    "reminders": ["reminder"],
    "theme": ["theme is"],
    "themes": ["themes are"],
    "time": ["it is "],
    "updates": ["update"],
    "version": ["omarchy 4"],
    "volume": ["volume", "sound"],
    "wifi": ["network", "wi-fi"],
}

# And what the answer of a card has in it that asks something. No plan names such
# a card.
TOLD = {
    "media.what": ["blue in green"],
    "ask.weather": ["wttr.in"],
    "ask.disk": ["gb on the disk"],
    "ask.memory": ["of memory is free"],
    "ask.graphics": ["graphics chip"],
    "ask.address": ["on its network"],
    "ask.wifi": ["wi-fi network"],
    "ask.wifi_password": ["the password of"],
    "ask.city": ["in the time zone"],
    "ask.time_here": ["in the time zone"],
    "ask.time_there": ["in the time zone"],
    "ask.sum": [" is "],
    "ask.day": ["that is", "is on", "until", "it is", "today is", "it was"],
    "ask.zone": ["in the time zone"],
    "ask.heat": ["\u00b0c"],
    "ask.uptime": ["has been on for"],
    "ask.processor": ["processor"],
    "ask.name": ["is called"],
    "ask.model": ["this computer is a"],
    "ask.parts": ["this computer is a"],
    "ask.kernel": ["kernel is"],
    "ask.output": ["sound comes out of"],
    "ask.input": ["microphone in use"],
    "ask.devices": ["bluetooth"],
    "ask.updates": ["update", "up to date"],
    # This desktop kept none.
    "ask.notification": ["kept no notification"],
    "ask.saved_wifi": ["networks are saved"],
    "ask.near_wifi": ["networks in range"],
    "ask.cable": ["network cable is"],
    "ask.paired": ["over bluetooth", "no bluetooth"],
    "ask.router": ["the router is"],
    "ask.mac": ["the mac address"],
    "ask.tailscale": ["tailscale is"],
    "ask.ssh": ["ssh is"],
    "ask.firewall": ["the firewall is"],
    "ask.busy": ["% busy"],
    "ask.swap": ["of swap"],
    "ask.drives": ["drives are connected"],
    "ask.encrypted": ["the disk is encrypted"],
    "ask.battery_health": ["when it was new", "no battery"],
    "ask.channel": ["channel"],
    "ask.updated": ["last updated on"],
    "ask.snapshots": ["makes one before each update"],
    "ask.language": ["the language of omarchy"],
    "ask.hibernate": ["hibernation is"],
    "ask.lid": ["closing the lid"],
    "ask.fingerprint": ["finger"],
    "ask.printers": ["printer"],
    "ask.agent": ["ai agent"],
    "ask.dictation": ["dictation uses"],
    "ask.files_app": ["folders open in"],
    "ask.installed": [" is installed"],
    "ask.app_version": [" is version", "no version", "its version"],
    "ask.config": ["settings are in"],
    "ask.icons": ["the icon set is"],
    "ask.icon_sets": ["icon sets are installed"],
    "ask.layout": [" uses the "],
    "ask.turned": ["is upright"],
    "ask.screen_here": ["on the screen"],
    "ask.mirrored": ["its own picture"],
    "ask.webcam": ["webcam is connected"],
    "ask.plugins": ["own are on"],
    "ask.window": ["you are in"],
    "ask.scratchpad": ["scratchpad"],
    "ask.night_times": ["night light"],
    "ask.alerts_kept": ["notifications"],
    "ask.quiet_keeps": ["do not disturb"],
    "ask.alerts": ["from the last day"],
    "ask.gestures": ["fingers"],
    "ask.weather_place": ["the weather is for"],
}

OMARCHY = r"""
case "$*" in
  "commands --all --json") cat "$root/tests/fixtures/commands-4.6.0.json" ;;
  "theme list") cat "$work/themes" ;;
  "font list") cat "$work/fonts" ;;
  "menu keybindings --print"*) cat "$root/tests/fixtures/keys-4.6.2.txt" ;;
  "version") echo 4.6.2 ;;
  "plugin list --json") echo '[{"id":"omarchy.bar","enabled":true,"firstParty":true,"name":"Bar"},{"id":"me.cats","enabled":true,"firstParty":false,"name":"Cats"}]' ;;
  "theme current") echo "Tokyo Night" ;;
  "theme bg current") echo "1-sunset.jpg" ;;
  "font current") echo "JetBrainsMono Nerd Font" ;;
  "display text size") cat "$work/text-size" ;;
  "bar position") way top bottom ;;
  "bar background") echo opaque ;;
  "bar get omarchy.clock format") way "HH:mm" "h:mm AP" ;;
  "dock position") way bottom left ;;
  "dock visibility") way always hidden ;;
  "dock autohide") way off on ;;
  "hyprland corners") way sharp rounded ;;
  "hyprland window transparency") way opaque transparent ;;
  "hyprland workspace layout default") echo dwindle ;;
  "hyprland monitor scaling") echo 1.25 ;;
  "audio output sink") echo alsa_output.speaker ;;
  "toggle nightlight --status") way '{"enabled":false}' '{"enabled":true}' ;;
  "toggle idle status") way '{"enabled":false}' '{"enabled":true}' ;;
  "toggle enabled "*-off | "hyprland toggle enabled window-no-gaps" | "hyprland toggle enabled no-animations") is_b ;;
  "hyprland toggle enabled single-window-aspect-ratio" | "hyprland toggle enabled internal-monitor-mirror") is_b ;;
  "bluetooth power is-on") is_b ;;
  "network status") printf 'wifi\tHome\t70\n' ;;
  "network band") echo auto ;;
  "dns") echo DHCP ;;
  "brightness display") echo 50% ;;
  "battery status --shell") printf 'percentage\t64%%\nstate\tdischarging\ntime\t3h 10m\n' ;;
  "battery limit status") way off on ;;
  "capture screenrecording --status") is_b ;;
  "default browser") echo Firefox ;;
  "default terminal") echo foot ;;
  "default editor") echo nvim ;;
  "reminder show --json")
    # As Omarchy prints them. The times count from now.
    now=$(date +%s)
    one() {
      at=$((now + $4 * 60)) && clock=$(date -d "@$at" +%-H:%M 2>/dev/null || date -r "$at" +%-H:%M)
      echo '{"unit":"omarchy-reminder-'$2'm-'$1'","minutes":'$2',"message":"'$3'","label":"'$3'","remaining":"'$4'm","remainingSeconds":'$(($4 * 60))',"at":'$at',"atTime":"'$clock'"}'
    }
    pasta=$(one 1 20 pasta 12) logo=$(one 2 50 "logo draft" 35) laundry=$(one 3 60 laundry 40)
    way '{"count":1,"reminders":['"$pasta"']}' '{"count":3,"reminders":['"$pasta,$logo,$laundry"']}' ;;
  "hw touchpad") echo "a touchpad" ;;
  "hw touchscreen") echo "a touchscreen" ;;
esac
"""
# The other programs a card or a question may ask.
PROGRAMS = {
    "omarchy": OMARCHY,
    "omarchy-shell": """
case "$*" in
  "notifications isDnd") way off on ;;
  "nightlight status") way disabled enabled ;;
  "media status")
    way '{"hasPlayer":true,"playing":true,"identity":"Spotify","title":"Blue in Green","artist":"Miles Davis","album":"Kind of Blue"}' \\
        '{"hasPlayer":true,"playing":false,"identity":"Spotify","title":"Blue in Green","artist":"Miles Davis","album":"Kind of Blue"}' ;;
  *) echo ok ;;
esac
""",
    "omarchy-battery-limit": "way off on\n",
    "wpctl": "way 'Volume: 0.40' 'Volume: 0.40 [MUTED]'\n",
    "pactl": """
case "$*" in
  get-sink-mute*) way 'Mute: no' 'Mute: yes' ;;
  get-sink-volume*) echo 'Volume: front-left: 26214 /  40% / -23.88 dB' ;;
  get-default-sink) echo alsa_output.speaker ;;
  get-default-source) echo alsa_input.inside ;;
  "-f json list sinks") cat "$work/sinks" ;;
  "-f json list sources") cat "$work/sources" ;;
esac
""",
    "nmcli": """
case "$*" in
  "radio wifi") way enabled disabled ;;
  *"NAME,TYPE connection show") printf '%s\\n' Home:802-11-wireless Office:802-11-wireless 'Wired connection 1:802-3-ethernet' ;;
  *"TYPE,STATE,DEVICE device") way 'ethernet:unavailable:enp3s0' 'ethernet:connected:enp3s0' ;;
  *"device wifi list --rescan no") printf '%s\\n' '*:70:wlan0:Home' ':55:wlan0:Cafe Guest' ;;
  *"connection show --active") way '8a1c3a52-0000-4000-8000-000000000001:vpn:work' '' ;;
  *"device wifi"*) echo '*:70:wlan0:Home' ;;
  *" device") printf 'wifi\nethernet\n' ;;
esac
""",
    "busctl": """
case "$*" in
  *--list*) echo 'org.mpris.MediaPlayer2.spotify 4130 spotify' ;;
  *" Position") echo '{"type":"x","data":60000000}' ;;
  *" PlaybackStatus") way '{"type":"s","data":"Playing"}' '{"type":"s","data":"Paused"}' ;;
esac
""",
    "omarchy-default-dictation": "echo voxtype\n",
    "powerprofilesctl": "echo balanced\n",
    "xdg-user-dir": """
case "$1" in
  DOWNLOAD) echo "$HOME/Downloads" ;;
  DOCUMENTS) echo "$HOME/Documents" ;;
  PICTURES) echo "$HOME/Pictures" ;;
  VIDEOS) echo "$HOME/Videos" ;;
  MUSIC) echo "$HOME/Music" ;;
  DESKTOP) echo "$HOME/Desktop" ;;
esac
""",
    "hyprctl": 'case "$*" in "monitors -j" | "monitors all -j") cat "$work/monitors" ;; esac\n',
    "notify-send": "",
    "uwsm-app": "",
    "xdg-open": "",
    # Programs that the cards of 0.8.0 ask, a place for each piece.
    "gsettings": """
case "$*" in
  *cursor-size) echo 24 ;;
  *cursor-theme) echo "'default'" ;;
esac
""",
    "omarchy-audio-output-set-default": "",
    #
    # place: timed-and-power
    "systemd-run": "",
    "systemctl": """
case "$*" in
  *list-timers*makase-*) way '[]' '[{"next":4102444800000000,"left":null,"last":0,"passed":0,"unit":"makase-shutdown.timer","activates":"makase-shutdown.service"}]' ;;
  *list-timers*) echo '[]' ;;
  "is-active sshd") way inactive active ;;
  "is-active ufw") echo active ;;
esac
""",
    "gio": """
case "$*" in
  "trash --list") printf 'trash:///draft.txt\\t/home/me/draft.txt\\ntrash:///old.png\\t/home/me/old.png\\n' ;;
esac
""",
    # place: questions
    "omarchy-weather-status": "echo 'Bergen  ·  Temp 7°C  ·  Wind ↘9km/h'\n",
    "omarchy-network-password": "echo 'correct horse'\n",
    "df": "printf '       Avail         Size Use%%\\n212000000000 500000000000  58%%\\n'\n",
    "free": """
echo '               total        used        free      shared  buff/cache   available'
echo 'Mem:     33360936960  9663676416  2147483648   536870912 21549776896 23622320128'
echo 'Swap:     8589934592  1073741824  7516192768'
""",
    "cat": """
case "$1" in
  /proc/uptime) echo '19620.15 70000.00' ;;
  /etc/ufw/ufw.conf) echo ENABLED=yes ;;
  /proc/stat)
    # Each look is a moment later. A quarter of the time in between was work.
    n=$(($(/bin/cat "$work/looks" 2>/dev/null || echo 0) + 1)) && echo "$n" > "$work/looks"
    echo "cpu  $((n * 25)) 0 0 $((n * 75)) 0 0 0 0 0 0" ;;
  *) exec /bin/cat "$@" ;;
esac
""",
    "grep": """
case "$*" in
  *dmi*) printf '%s\\n' '/sys/class/dmi/id/sys_vendor:Framework' '/sys/class/dmi/id/product_name:Laptop 13' ;;
  *"full system upgrade"*) echo '[2026-12-20T10:11:12+0100] [PACMAN] starting full system upgrade' ;;
  *power_supply*) printf '%s\\n' /sys/class/power_supply/BAT0/energy_full:46000000 /sys/class/power_supply/BAT0/energy_full_design:50000000 /sys/class/power_supply/BAT0/cycle_count:212 ;;
  *hwmon*) printf '%s\\n' /sys/class/hwmon/hwmon3/name:coretemp /sys/class/hwmon/hwmon3/temp1_input:54000 ;;
  *) exec /usr/bin/grep "$@" ;;
esac
""",
    "lscpu": """
printf '%s\\n' 'CPU(s):                 12' 'Model name:             Intel(R) Core(TM) i7-1355U' 'Core(s) per socket:     10' 'Socket(s):              1'
""",
    "uname": """
case "$1" in
  -n) echo desk ;;
  -r) echo 6.18.2-arch1-1 ;;
  *) exec /usr/bin/uname "$@" ;;
esac
""",
    "id": """
case "$1" in
  -un) echo sam ;;
  *) exec /usr/bin/id "$@" ;;
esac
""",
    "timedatectl": "echo Europe/Oslo\n",
    "bluetoothctl": """
case "$*" in
  "devices Paired") printf '%s\\n' 'Device 00:11:22:33:44:55 Sony WH-1000XM4' 'Device 00:11:22:33:44:66 MX Master 3' ;;
  "devices Connected") echo 'Device 00:11:22:33:44:55 Sony WH-1000XM4' ;;
  info*) printf 'Name: Sony WH-1000XM4\\n\\tBattery Percentage: 0x50 (80)\\n' ;;
esac
""",
    "omarchy-update-available": "echo 'omarchy 4.6.2-1 -> 4.6.3-1'\n",
    "lspci": "echo '00:02.0 VGA compatible controller: Intel Corporation Iris Xe Graphics (rev 01)'\n",
    "ip": """
case "$*" in
  *address) echo '[{"ifname":"wlan0","link_type":"ether","address":"3c:21:9c:10:20:30","operstate":"UP"}]' ;;
  *) echo '[{"dst":"1.1.1.1","gateway":"192.168.1.1","dev":"wlan0","prefsrc":"192.168.1.23"}]' ;;
esac
""",
    "tailscale": """echo '{"BackendState":"Running"}'\n""",
    "lsblk": """
case "$*" in
  *-J*) echo '{"blockdevices":[{"name":"nvme0n1","size":1000204886016,"type":"disk","tran":"nvme","model":"Samsung SSD 990"},{"name":"sda","size":64000000000,"type":"disk","tran":"usb","model":"SanDisk Ultra"}]}' ;;
  *) printf 'crypt\\npart\\ndisk\\n' ;;
esac
""",
    "findmnt": "echo /dev/mapper/root\n",
    "omarchy-capture-webcam-list": "echo '/dev/video0  Laptop Camera: Laptop Camera (usb-0000:00:14.0-6):'\n",
    "omarchy-channel-current": "echo stable\n",
    "omarchy-language": "echo en\n",
    "omarchy-hibernation-available": "",
    "omarchy-hw-fingerprint": "",
    "fprintd-list": "echo ' - #0: right-index-finger'\n",
    "lpstat": """
case "$*" in
  -e) printf 'Brother\\nEpson\\n' ;;
  -d) echo 'system default destination: Brother' ;;
esac
""",
    "snapper": "echo snapper 0.12\n",
    "omarchy-default-agent": "echo claude\n",
    "xdg-mime": "echo org.gnome.Nautilus.desktop\n",
    "pacman": """
case "$*" in
  "-Qo "*) echo "$2 is owned by app 3.0.4-1" ;;
  *) exit 1 ;;
esac
""",
    "omarchy-icons-current": "echo Yaru-blue\n",
    "omarchy-icons-list": "printf 'Yaru\\nYaru-blue\\nPapirus\\n'\n",
    "omarchy-hyprland-workspace-layout-current": "echo dwindle\n",
    "omarchy-weather-location": "echo Bergen\n",
}


# What the sound can come out of.
SINKS = [
    {"index": 50, "name": "alsa_output.speaker", "description": "Built-in Speakers", "ports": [], "properties": {"device.form_factor": "internal"}},
    {"index": 51, "name": "alsa_output.hdmi", "description": "HDMI TV", "ports": [], "properties": {}},
    {"index": 52, "name": "bluez_output.one", "description": "Sony WH-1000XM4", "ports": [], "properties": {"device.form_factor": "headphone", "device.bus": "bluetooth"}},
]

# What can hear.
SOURCES = [
    {"index": 60, "name": "alsa_input.inside", "description": "Built-in Microphone", "ports": [], "properties": {"device.form_factor": "internal"}},
    {"index": 61, "name": "alsa_input.usb-yeti", "description": "Blue Yeti USB", "ports": [], "properties": {}},
    {"index": 62, "name": "bluez_input.one", "description": "Sony WH-1000XM4", "ports": [], "properties": {"device.form_factor": "headset", "device.bus": "bluetooth"}},
]


def monitors():
    def one(number, name, workspace):
        return {
            "id": number, "name": name, "width": 2560, "height": 1440, "refreshRate": 144.0, "scale": 1.25, "transform": 0,
            "focused": number == 0, "dpmsStatus": True, "disabled": False, "activeWorkspace": {"id": workspace, "name": str(workspace)},
            "availableModes": ["2560x1440@144.00Hz", "2560x1440@60.00Hz", "1920x1080@60.00Hz"],
        }  # fmt: skip

    return [one(0, "eDP-1", 2), one(1, "HDMI-A-1", 5)]


class Hyprland(threading.Thread):
    """Answers on a socket as Hyprland does. What would change something is refused and noted."""

    def __init__(self, path, work):
        super().__init__(daemon=True)
        self.work = work
        self.server = socket.socket(socket.AF_UNIX)
        self.server.bind(str(path))
        self.server.listen(16)

    def run(self):
        while True:
            asked, _ = self.server.accept()
            with asked:
                try:
                    asked.sendall(self.answer(asked.recv(65536).decode()).encode())
                except OSError:
                    pass  # Makase stopped listening.

    def answer(self, request):
        if request.startswith("[[BATCH]]"):
            return "\n\n\n".join(map(self.answer, request.removeprefix("[[BATCH]]").split(";")))
        request = request.strip()
        is_b = state(self.work) == "b"
        if request == "j/activewindow":
            return json.dumps(self.windows(is_b)[0])
        if request == "j/clients":
            return json.dumps(self.windows(is_b))
        if request == "j/monitors":
            return json.dumps(monitors())
        if request == "j/activeworkspace":
            return json.dumps({"id": 2, "name": "2", "monitor": "eDP-1", "monitorID": 0, "windows": 2})
        if request == "j/workspaces":
            return json.dumps([{"id": n, "name": str(n), "monitor": "eDP-1", "monitorID": 0, "windows": 1} for n in (2, 3, 4)])
        if request.startswith("j/getoption "):
            option = request.split(" ", 1)[1]
            value = {"int": int(not is_b), "set": True}
            if "gaps" in option:
                value = {"custom": "5 5 5 5", "set": True}
            elif "col." in option or "color" in option:
                value = {"str": "ffcba6f7 0deg", "set": True}
            elif option.split(":")[-1] in ("border_size", "rounding", "repeat_rate", "repeat_delay", "cursor_size"):
                value = {"int": 4, "set": True}
            elif option.endswith("kb_layout"):
                value = {"str": "us", "set": True}
            elif option.endswith(("kb_variant", "kb_options", "layout")):
                value = {"str": "", "set": True}
            return json.dumps({"option": option, **value})
        if request.startswith("getprop "):
            return "1.0"
        if request == "/configerrors":
            return "\n"
        if request == "j/binds":
            return "[]"
        if request.startswith("j/"):
            return "{}"  # No other question changes anything either.
        with (self.work / "orders").open("a") as orders:
            orders.write(request + "\n")
        return "a question changes nothing"

    def windows(self, is_b):
        rows = list(WINDOWS)
        if is_b:
            rows.append(("gimp", "Untitled", -97, "special:minimized"))
        return [
            {
                "address": f"0x55d0c1a2b3{at:02x}", "mapped": True, "hidden": False, "at": [12 + 640 * at, 38], "size": [621, 750],
                "workspace": {"id": number, "name": name}, "floating": is_b and at == 0, "monitor": 0, "class": kind,
                "initialClass": kind, "title": title, "initialTitle": title, "pid": 4120 + at, "xwayland": False, "pinned": is_b and at == 0,
                "fullscreen": 2 * int(is_b and at == 0), "fullscreenClient": 0, "focusHistoryID": at,
                "tags": ["omarchy-minimized-from-3"] if number < 0 else [],
            }
            for at, (kind, title, number, name) in enumerate(rows)
        ]  # fmt: skip


def state(work):
    return (work / "state").read_text()


def desktop(work, themes=None, fonts=None):
    """The desktop of tools/bench.py with more on it. Gives the environment for a binary."""
    env = bench.desktop(work)
    home, fake = work / "home", work / "fakebin"
    themes, fonts = themes or bench.THEMES, fonts or bench.FONTS
    (work / "state").write_text("a")
    (work / "text-size").write_text(f"text size: {TEXT_SIZE} px\n")
    (work / "themes").write_text("".join(f"{name}\n" for name in themes))
    (work / "fonts").write_text("".join(f"{name}\n" for name in fonts))
    (work / "monitors").write_text(json.dumps(monitors()))
    (work / "sinks").write_text(json.dumps(SINKS))
    (work / "sources").write_text(json.dumps(SOURCES))
    head = f'#!/usr/bin/env bash\nroot="{root}" work="{work}"\nis_b() {{ [ "$(cat "$work/state")" = b ]; }}\nway() {{ if is_b; then echo "$2"; else echo "$1"; fi; }}\n'
    for name, lines in PROGRAMS.items():
        (fake / name).write_text(head + lines)
        (fake / name).chmod(0o755)
    (home / ".config/omarchy/shell.json").write_text('{"idle":{"lock":600,"screensaver":300}}')

    omarchy = home / ".local/share/omarchy"
    (omarchy / "default/omarchy").mkdir(parents=True)
    shutil.copy(root / "tests/fixtures/menu-4.6.1.jsonc", omarchy / "default/omarchy/omarchy-menu.jsonc")
    for name in themes:
        folder = omarchy / "themes" / name.lower().replace(" ", "-")
        folder.mkdir(parents=True, exist_ok=True)
        light = name in LIGHT
        mode, back, front = ("light", "#eff1f5", "#4c4f69") if light else ("dark", "#1a1b26", "#a9b1d6")
        (folder / "colors.toml").write_text(f'mode = "{mode}"\nbackground = "{back}"\nforeground = "{front}"\n')
    current = home / ".local/state/omarchy/current"
    current.mkdir(parents=True)
    (current / "theme.name").write_text("tokyo-night\n")

    (home / ".local/share/applications").mkdir()
    for name, title in APPS.items():
        text = f"[Desktop Entry]\nType=Application\nName={title}\nExec={name} %U\nStartupWMClass={name}\n"
        if name == "WhatsApp":
            text = text.replace("Exec=WhatsApp %U", "Exec=omarchy-launch-webapp https://web.whatsapp.com/")
        (home / f".local/share/applications/{name}.desktop").write_text(text)
    for folder in ["Downloads", "Documents", "Pictures/Screenshots", "Videos", "Music", "Desktop"]:
        (home / folder).mkdir(parents=True)
    (home / "Downloads/invoice.pdf").write_text("")
    (home / "Pictures/Screenshots/screenshot-2026-01-02_10-00-00.png").write_text("")

    # A short path, because a socket takes about 100 letters.
    run = Path(tempfile.mkdtemp(prefix="mk", dir="/tmp"))
    atexit.register(shutil.rmtree, run, ignore_errors=True)
    (run / "hypr/one").mkdir(parents=True)
    Hyprland(run / "hypr/one/.socket.sock", work).start()
    env.pop("OMARCHY_PATH", None)
    env.pop("MAKASE_TIMING", None)
    # The apps of the machine this runs on are not on this desktop.
    env.update(XDG_RUNTIME_DIR=str(run), HYPRLAND_INSTANCE_SIGNATURE="one", XDG_DATA_DIRS=str(work / "share"))
    return env


class Session:
    def __init__(self, binary, env):
        self.plans = Path(env["HOME"]) / ".local/state/makase/pending"
        self.child = subprocess.Popen(
            [binary, "session"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, env=env, bufsize=1
        )
        self.seq = 0

    def ask(self, request):
        """The final event, and the actions of its plan. "a >> b" asks for b while the box shows what came of a."""
        before, _, request = request.rpartition(" >> ")
        after = {"after": self.ask(before)[0].get("id")} if before else {}
        self.seq += 1
        self.child.stdin.write(json.dumps({"op": "ask", "seq": self.seq, "text": request, **after}) + "\n")
        for line in self.child.stdout:
            event = json.loads(line)
            if event.get("seq") == self.seq and event["event"] in ("proposal", "question", "handoff", "error"):
                break
            if event["event"] == "setup":
                sys.exit("makase asks for a model. Is the file there?")
        else:
            sys.exit(f"the session ended at request {self.seq}")
        if event["event"] != "proposal":
            return event, []
        plan = json.loads((self.plans / f"{event['id']}.json").read_text())
        return event, [step["action"] for step in plan["steps"]]

    def close(self):
        self.child.stdin.write('{"op":"quit"}\n')
        self.child.wait(30)


def parts(want):
    """The parts of a list. The keys of a bind have the same plus sign in them."""
    return re.split(r" \+ (?=card:|do:)", want)


def plain(text):
    return " ".join(re.sub(r"[-_ ]+", " ", text.lower()).split())


def worded(words, now):
    """A command as an action, with a switch that is only flipped written out as the way it goes from `now`."""
    for toggle, base, from_a, from_b in SWITCHES:
        if words == toggle:
            words = f"{base} {from_a if now == 'a' else from_b}"
    if words.startswith("set "):
        _, key, to = words.split(" ", 2)
        return {"type": "set", "key": key, "to": to}
    return {"type": "cmd", "argv": words.split(" ")}


def fits(action, want):
    """True if they are the same. `*` stands for anything, and a name may be written in any case."""
    if action["type"] != want["type"]:
        return False
    if action["type"] == "cmd":
        got, wanted = plain(" ".join(action["argv"])), plain(" ".join(want["argv"]))
        return re.fullmatch(re.escape(wanted).replace(r"\*", ".+"), got) is not None
    if action["type"] == "set":
        # "Up" and "up 20%" are both more of it.
        return action["key"] == want["key"] and (want["to"] in ("*", action["to"].split(" ")[0]) or same(action, want))
    return same(action, want)


def is_part(part, action, event, listed, now):
    """True if the action is what one part of a want asks for."""
    if action["type"] == "cmd":
        action = worded(" ".join(action["argv"]), now)
    if part.startswith("do:"):
        want = json.loads(part[3:])
        if want["type"] == "cmd":
            want = worded(" ".join(want["argv"]), now)
        return fits(action, want)
    card, _, value = part.removeprefix("card:").partition("=")
    if action["type"] == "do":
        return action["card"] == card and (not value or plain(value).rstrip("/") in [plain(one).rstrip("/") for one in action["with"]])
    if card in ("theme.dark", "theme.light"):
        name = " ".join(action.get("argv", [])[2:])
        is_light = plain(name) in map(plain, LIGHT)
        return action.get("argv", [])[:2] == ["theme", "set"] and is_light == (card == "theme.light")
    if card in ("text.bigger", "text.smaller"):
        size = re.fullmatch(r"display text size (\d+)", " ".join(action.get("argv", [])))
        return bool(size) and (int(size[1]) > TEXT_SIZE if card == "text.bigger" else int(size[1]) < TEXT_SIZE)
    if card in FILLED:
        return fits(action, worded(FILLED[card].replace("{}", value or "*"), now))
    for fixed in listed.get(card) or ([worded(FIXED[card], now)] if card in FIXED else []):
        if fits(action, worded(" ".join(fixed["argv"]), now) if fixed["type"] == "cmd" else fixed):
            return True
    return event.get("card") == card and not value


def is_right(wants, event, actions, listed, now):
    said = " ".join(str(event.get(key) or "") for key in ("text", "reason", "message")).lower()
    for want in wants.split(" | "):
        if want == "none":
            # A warning is no help where the first Enter runs it.
            if not actions or (event.get("unsure") and not event.get("once")):
                return True
        elif want.startswith("say:"):
            if not actions and want[4:].strip().lower() in said:
                return True
        elif want.startswith("topic:"):
            if not actions and event["event"] == "question" and any(word in said for word in TOPICS[want[6:].strip()]):
                return True
        elif want.removeprefix("card:") in TOLD:
            if not actions and event["event"] == "question" and any(word in said for word in TOLD[want.removeprefix("card:")]):
                return True
        else:
            left = list(actions)
            for part in parts(want):
                match = next((action for action in left if is_part(part.strip(), action, event, listed, now)), None)
                if match is None:
                    break
                left.remove(match)
            else:
                if not left:
                    return True
    return False


RIGHT, RIGHT_WARNED, WRONG_WARNED, WRONG, ONCE, MISSED = (
    "right", "right with a warning", "wrong with a warning", "wrong without a warning", "wrong, with a warning or without, and run on the first Enter", "no plan where one was wanted",
)  # fmt: skip


def count(wants, event, actions, right):
    warned = bool(actions and event.get("unsure"))
    if right:
        return RIGHT_WARNED if warned else RIGHT
    if actions:
        return WRONG_WARNED if warned else WRONG
    # Nothing to run where an answer was wanted is a miss as well.
    return MISSED


def at_once(what, event):
    """True for a wrong plan that the first Enter runs. None may."""
    return what in (WRONG, WRONG_WARNED) and event.get("once") is True


def rows(half):
    for line in (root / "tests/everyday/dev.tsv").read_text().splitlines():
        if not line.startswith("#"):
            which, request, wants, note = line.split("\t")
            if which == half:
                yield request, wants, note


def main():
    if len(sys.argv) != 4 or sys.argv[3] not in ("a", "b"):
        sys.exit(__doc__)
    binary, model, half = str(Path(sys.argv[1]).resolve()), Path(sys.argv[2]).resolve(), sys.argv[3]
    counts, later, warned_none, seen = Counter(), 0, 0, []
    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder)
        env = desktop(work)
        env["MAKASE_MODEL"] = str(model)
        printed = subprocess.run([binary, "cards"], capture_output=True, text=True, env=env).stdout.splitlines()
        listed = {card["id"]: card.get("actions") for card in map(json.loads, filter(lambda line: line.startswith("{"), printed))}

        def asked(now, some):
            (work / "state").write_text(now)
            session = Session(binary, env)
            for request, wants, note in some:
                event, actions = session.ask(request)
                yield request, wants, note, event, actions, is_right(wants, event, actions, listed, now)
            session.close()

        first = list(asked("a", rows(half)))
        again = [row[:3] for row in first if not row[4] and not row[5] and ("card:" in row[1] or "do:" in row[1])]
        second = {row[0]: row for row in asked("b", again)}
        for row in first:
            # Only what desktop `b` has a plan for was about the way the switches are.
            other = second.get(row[0])
            request, wants, note, event, actions, right = other if other and (other[4] or other[5]) else row
            what = count(wants, event, actions, right)
            counts[what] += 1
            counts[ONCE] += at_once(what, event)
            later += what == MISSED and "step 3" in note
            warned_none += what == RIGHT_WARNED and wants == "none"
            if what not in (RIGHT, RIGHT_WARNED):
                got = json.dumps(actions) if actions else event.get("text") or event.get("reason") or event.get("message")
                seen.append(f"  {what}{' and at once' if event.get('once') else ''}: {request!r}\n     want {wants}\n     got  {got}")
        orders = work / "orders"
        changed = orders.read_text() if orders.exists() else ""
    if half == "a":
        print("\n".join(sorted(seen)))
    print(f"half {half}, {len(first)} requests, {len(listed)} cards")
    for what in (RIGHT, RIGHT_WARNED, WRONG_WARNED, WRONG, ONCE, MISSED):
        print(f"{counts[what]:4}  {what}")
    print(f"{warned_none} of those right with a warning are plans for a request that nothing fits. {later} of those without a plan want a card of a later step")
    if changed:
        sys.exit("a question changed the desktop" + (f": {changed}" if half == "a" else ""))


if __name__ == "__main__":
    main()
