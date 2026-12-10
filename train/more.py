"""Items for what Makase learned after its first model: settings with values,
key remaps, window actions on keys, the Omarchy menu, backgrounds by name,
autostart and the dock.

`spec.items()` calls `add_items` after its own items, with a random stream of
its own, so the older items keep their keys and the rows already written for
them stay valid.
"""

import random
import re

import wire

# ---------------------------------------------------------------- commands with no value to copy

V_PANEL = "This opens the panel right now. It is not a keyboard shortcut."
V_SHOT = "This takes the screenshot right now. It is not a keyboard shortcut."

FIXED = [
    (["theme", "bg", "intro", "enable"], "theme", "Turn on the short intro animation that plays when the background changes.", ""),
    (["theme", "bg", "intro", "disable"], "theme", "Turn off the intro animation that plays when the background changes.", ""),
    (["font", "cjk", "jp"], "cjk", "Show Chinese, Japanese and Korean characters in their Japanese forms.", "People call these CJK glyphs or Han characters."),
    (["font", "cjk", "kr"], "cjk", "Show Chinese, Japanese and Korean characters in their Korean forms.", ""),
    (["font", "cjk", "sc"], "cjk", "Show Chinese, Japanese and Korean characters in their Simplified Chinese forms.", ""),
    (["font", "cjk", "tc"], "cjk", "Show Chinese, Japanese and Korean characters in their Traditional Chinese (Taiwan) forms.", ""),
    (["font", "cjk", "hk"], "cjk", "Show Chinese, Japanese and Korean characters in their Hong Kong forms.", ""),
    (["font", "cjk", "default"], "cjk", "Put the forms of Chinese, Japanese and Korean characters back to the default.", ""),
    (["bar", "reset"], "bar", "Go back to the built-in Omarchy bar, dropping a custom bar.", "This is about which bar is used, not where it sits."),
    (["launch", "about"], "about", "Show the About window with information about this system: version, hardware, uptime.", "People ask what version of Omarchy they run, or for system info."),
    (["hyprland", "workspace", "layout", "toggle"], "layout", "Switch the current workspace to the next layout (cycles tiling, scrolling, floating).", "This changes the workspace in use now, not the default for new ones."),
    (["hyprland", "window", "single", "square", "aspect", "toggle"], "window", "Toggle whether a window that is alone on its workspace is kept square instead of filling the screen.", ""),
    (["hyprland", "window", "close", "all"], "window", "Close every open window.", ""),
    (["hyprland", "monitor", "internal", "off"], "monitor", "Turn the laptop's own built-in screen off.", "Used when an external monitor is plugged in."),
    (["hyprland", "monitor", "internal", "on"], "monitor", "Turn the laptop's own built-in screen back on.", ""),
    (["hyprland", "monitor", "internal", "toggle"], "monitor", "Toggle the laptop's own built-in screen. The user does not say on or off.", ""),
    (["hyprland", "monitor", "internal", "mirror", "on"], "monitor", "Mirror the laptop screen onto the external display, so both show the same thing.", "People say mirror or duplicate the display, often for a projector."),
    (["hyprland", "monitor", "internal", "mirror", "off"], "monitor", "Stop mirroring the laptop screen, so each display shows its own desktop again.", ""),
    (["audio", "output", "switch"], "audio", "Switch the sound to the next audio output device (speakers, headphones, HDMI).", "No particular device is named."),
    (["toggle", "touchscreen"], "device", "Toggle the touchscreen. The user does not say on or off.", ""),
    (["toggle", "touchscreen", "on"], "device", "Turn the touchscreen on.", ""),
    (["toggle", "touchscreen", "off"], "device", "Turn the touchscreen off, so touching the screen does nothing.", ""),
    (["toggle", "screensaver"], "power", "Turn the screensaver off for good, or back on. This is a plain toggle.", "This is about whether the screensaver ever appears. It does not start it now."),
    (["toggle", "suspend"], "power", "Add or remove the Suspend entry in the system menu. This is a plain toggle.", "It does not suspend the computer now."),
    (["network", "band", "auto"], "network", "Let Wi-Fi pick its band by itself again.", ""),
    (["network", "band", "2.4"], "network", "Keep Wi-Fi on the 2.4 GHz band.", ""),
    (["network", "band", "5"], "network", "Keep Wi-Fi on the 5 GHz band.", ""),
    (["network", "band", "6"], "network", "Keep Wi-Fi on the 6 GHz band.", ""),
    (["dns", "Cloudflare"], "network", "Use Cloudflare for DNS (1.1.1.1).", ""),
    (["dns", "Google"], "network", "Use Google for DNS (8.8.8.8).", ""),
    (["dns", "DHCP"], "network", "Use the DNS server the network hands out (automatic, DHCP), dropping a custom one.", ""),
    (["powerprofiles", "set", "autodetect", "performance"], "profile", "Switch the power profile to performance.", "No mention of battery or wall power."),
    (["powerprofiles", "set", "autodetect", "balanced"], "profile", "Switch the power profile to balanced.", "No mention of battery or wall power."),
    (["powerprofiles", "set", "autodetect", "power-saver"], "profile", "Switch the power profile to power saver.", "No mention of battery or wall power. People say battery saver or low power mode."),
    (["powerprofiles", "set", "battery", "power-saver"], "profile", "Use the power saver profile whenever the laptop runs on battery.", "The request must say this is for when on battery."),
    (["powerprofiles", "set", "battery", "balanced"], "profile", "Use the balanced power profile whenever the laptop runs on battery.", "The request must say this is for when on battery."),
    (["powerprofiles", "set", "battery", "performance"], "profile", "Use the performance power profile whenever the laptop runs on battery.", "The request must say this is for when on battery."),
    (["powerprofiles", "set", "ac", "performance"], "profile", "Use the performance power profile whenever the laptop is plugged in.", "The request must say this is for when plugged in or on AC power."),
    (["powerprofiles", "set", "ac", "balanced"], "profile", "Use the balanced power profile whenever the laptop is plugged in.", "The request must say this is for when plugged in or on AC power."),
    (["powerprofiles", "set", "ac", "power-saver"], "profile", "Use the power saver profile whenever the laptop is plugged in.", "The request must say this is for when plugged in or on AC power."),
    (["capture", "screenshot"], "capture", "Take a screenshot, without saying of what.", V_SHOT),
    (["capture", "screenshot", "region"], "capture", "Take a screenshot of a region the user drags out.", V_SHOT),
    (["capture", "screenshot", "windows"], "capture", "Take a screenshot of one window.", V_SHOT),
    (["capture", "screenshot", "fullscreen"], "capture", "Take a screenshot of the whole screen.", V_SHOT),
    (["capture", "screenshot", "fullscreen", "copy"], "capture", "Take a screenshot of the whole screen and put it on the clipboard.", V_SHOT),
    (["capture", "screenshot", "region", "copy"], "capture", "Take a screenshot of a region and put it on the clipboard.", V_SHOT),
    (["capture", "screenshot", "fullscreen", "save"], "capture", "Take a screenshot of the whole screen and save it to a file.", V_SHOT),
    (["capture", "screenshot", "region", "save"], "capture", "Take a screenshot of a region and save it to a file.", V_SHOT),
    (["shell", "shell", "toggle", "omarchy.clipboard"], "panel", "Open the clipboard history panel.", V_PANEL),
    (["shell", "shell", "toggle", "omarchy.emojis"], "panel", "Open the emoji picker.", V_PANEL),
    (["shell", "shell", "toggle", "omarchy.audio"], "panel", "Open the audio panel, where sound devices and volumes are.", V_PANEL),
    (["shell", "shell", "toggle", "omarchy.bluetooth"], "panel", "Open the Bluetooth panel, where devices are paired and connected.", V_PANEL + " People ask to pair or connect a Bluetooth device."),
    (["shell", "shell", "toggle", "omarchy.monitor"], "panel", "Open the monitor panel.", V_PANEL),
    (["shell", "shell", "toggle", "omarchy.clock"], "panel", "Open the clock panel with the calendar.", V_PANEL),
    (["shell", "shell", "toggle", "omarchy.network"], "panel", "Open the network panel, where Wi-Fi networks are joined.", V_PANEL + " People ask to connect to Wi-Fi or pick a network."),
    (["shell", "shell", "toggle", "omarchy.power"], "panel", "Open the power panel with the battery and power profiles.", V_PANEL),
]
SCALES = ["1", "1.25", "1.5", "1.6", "1.75", "2", "2.5", "3", "4"]

# ---------------------------------------------------------------- the Omarchy menu

ROUTE_DESC = {
    "system.suspend": "Suspend the computer now (sleep, keeping everything in memory).",
    "system.hibernate": "Hibernate the computer now (save to disk and power off).",
    "learn.keybindings": "Show the list of keyboard shortcuts.",
    "learn.omarchy": "Open the Omarchy manual.",
    "appearance.theme": "Open the theme picker to browse themes. No theme is named.",
    "appearance.background": "Open the background (wallpaper) picker to browse images. No image is named.",
    "appearance.font": "Open the font picker to browse fonts. No font is named.",
    "appearance.top-bar.indicators.battery-percentage-on": "Show the battery percentage as a number in the bar.",
    "appearance.top-bar.indicators.battery-percentage-off": "Hide the battery percentage number in the bar.",
    "appearance.branding.about.text": "Edit the text logo shown in the About window.",
    "appearance.branding.about.image": "Make the logo in the About window from an image.",
    "appearance.branding.about.default": "Put the logo in the About window back to the default.",
    "appearance.branding.screensaver.text": "Edit the text the screensaver shows.",
    "appearance.branding.screensaver.image": "Make the screensaver's art from an image.",
    "appearance.branding.screensaver.default": "Put the screensaver's art back to the default.",
    "appearance.unlock": "Change the look of the unlock screen shown at boot when the disk password is typed.",
    "trigger.capture.screenrecord.stop": "Stop the screen recording that is running.",
    "trigger.capture.screenrecord": "Record the screen (open the screen recording choices).",
    "trigger.capture.text": "Grab text from the screen (OCR): select an area and copy the text in it.",
    "trigger.capture.qr": "Scan a QR code that is on the screen.",
    "trigger.capture.color": "Pick a color from the screen (color picker, eyedropper).",
    "trigger.capture.screenrecord.no-audio": "Record the screen with no sound.",
    "trigger.capture.screenrecord.desktop-audio": "Record the screen with the computer's sound.",
    "trigger.capture.screenrecord.microphone": "Record the screen with the computer's sound and the microphone.",
    "trigger.capture.screenrecord.webcam": "Record the screen with sound, the microphone and the webcam.",
    "trigger.transcode": "Convert (transcode) a video or image file to another format.",
    "trigger.share.clipboard": "Share what is on the clipboard with a nearby device.",
    "trigger.share.file": "Share a file with a nearby device.",
    "trigger.share.folder": "Share a folder with a nearby device.",
    "trigger.share.receive": "Receive a file from a nearby device.",
    "trigger.tests.network-speedtest": "Run an internet speed test.",
    "trigger.tests.disk-speedtest": "Run a disk speed test.",
    "setup.monitors": "Open the monitor configuration file to edit it by hand.",
    "setup.keybindings": "Open the keybindings file to edit shortcuts by hand.",
    "setup.input": "Open the input settings file to edit mouse and keyboard options by hand.",
    "setup.typing.keyboard": "Open the keyboard layout setup. No layout is named.",
    "setup.typing.input": "Set up an input method for typing Chinese, Japanese, Korean or other scripts.",
    "setup.language": "Change the language the system is shown in.",
    "setup.network.dns.custom": "Set a custom DNS server by typing its address.",
    "setup.network.qr": "Show a QR code for sharing the current Wi-Fi network.",
    "setup.plugin.enable": "Enable a plugin or a bar widget.",
    "setup.plugin.disable": "Disable a plugin or a bar widget.",
    "setup.plugin.add": "Add a plugin from a repository.",
    "setup.plugin.clone": "Make a copy of a plugin to customize.",
    "setup.plugin.remove": "Remove a plugin.",
    "setup.security.fingerprint": "Set up the fingerprint reader for unlocking.",
    "setup.security.fido2": "Set up a FIDO2 security key (such as a YubiKey).",
    "setup.security.sshd": "Turn on the SSH server so other machines can log in to this one.",
    "setup.security.ssh-agent": "Set up the SSH agent.",
    "setup.security.sudoless-docker": "Let Docker run without sudo.",
    "setup.config.git": "Set up Git (name and email).",
    "setup.config.hyprland": "Open the Hyprland config file to edit it by hand.",
    "setup.config.hyprsunset": "Open the night light (hyprsunset) config file to edit it by hand.",
    "setup.config.xcompose": "Open the XCompose file to edit compose key sequences.",
    "setup.direct-boot": "Set up direct boot, which skips the boot menu.",
    "install.package": "Install a software package from the official repositories.",
    "install.style.theme": "Install a new theme, without giving its address.",
    "install.style.background": "Add a new background image to the collection, picking it from a file chooser.",
    "install.webapp": "Install a website as a web app.",
    "install.tui": "Add a terminal program to the app launcher.",
    "install.windows": "Install a Windows virtual machine.",
    "install.aur": "Install a package from the AUR (Arch User Repository).",
    "install.preinstalls": "Put back the apps that came preinstalled with Omarchy.",
    "remove.package": "Remove (uninstall) a software package.",
    "remove.theme": "Remove an extra theme, without naming it.",
    "remove.webapp": "Remove a web app.",
    "remove.tui": "Remove a terminal program from the app launcher.",
    "remove.windows": "Remove the Windows virtual machine.",
    "remove.preinstalls": "Remove the apps that came preinstalled with Omarchy.",
    "remove.security.fingerprint": "Remove the fingerprint login.",
    "remove.security.fido2": "Remove the FIDO2 security key login.",
    "remove.security.sshd": "Turn off the SSH server.",
    "remove.security.sudoless-docker": "Make Docker need sudo again.",
    "update.omarchy": "Update the system (Omarchy and all its packages).",
    "update.kernel": "Update the Linux kernel.",
    "update.themes": "Update the extra themes that were installed.",
    "update.firmware": "Update the device firmware.",
    "update.timezone": "Change the timezone.",
    "update.time": "Fix the clock by syncing the time.",
    "update.channel.stable": "Switch Omarchy updates to the stable channel.",
    "update.channel.rc": "Switch Omarchy updates to the release candidate (RC) channel.",
    "update.channel.edge": "Switch Omarchy updates to the edge channel.",
    "update.channel.dev": "Switch Omarchy updates to the dev channel.",
    "update.config.hyprland": "Reset the Hyprland config to Omarchy's default.",
    "update.config.hyprsunset": "Reset the night light (hyprsunset) config to Omarchy's default.",
    "update.config.plymouth": "Reset the boot splash (Plymouth) to Omarchy's default.",
    "update.config.tmux": "Reset the tmux config to Omarchy's default.",
    "update.config.shell": "Reset the desktop shell config (bar and panels) to Omarchy's default.",
    "update.password.drive": "Change the drive encryption password.",
    "update.password.user": "Change the user's login password.",
}
V_PICK = "The request must ask to open, show, browse or list these. It must not ask to change to one, which would need a name."
ROUTE_VOCAB = {"appearance.theme": V_PICK, "appearance.background": V_PICK, "appearance.font": V_PICK,
               "setup.typing.keyboard": "The request must ask to open the keyboard setup. It must not ask to change the layout, which would need a name.",
               "setup.monitors": "The request must ask to open or edit the monitor settings or config. It names no resolution, rotation or refresh rate.",
               "install.style.theme": "The request gives no web address.", "remove.theme": "The request names no theme.",
               "system.suspend": "This suspends right now. It is not about the Suspend entry in a menu.",
               "trigger.capture.screenrecord": "This is a video recording of the screen, not a still screenshot."}
ROUTE_KINDS = {"Browser": "the {} web browser", "Editor": "the {} editor", "Terminal": "the {} terminal", "Font": "the {} font",
               "AI": "{} (an AI tool)", "Gaming": "{} (for gaming)", "Service": "{}", "Dictation": "{} dictation"}
# Asked for by name, with no menu entry of its own. The package picker takes it from there.
PACKAGES = ["ripgrep", "fzf", "htop", "GIMP", "VLC", "Inkscape", "Blender", "OBS", "Discord", "Thunderbird", "LibreOffice", "Krita",
            "Postgres", "Redis", "Audacity", "Kdenlive", "qBittorrent", "Obsidian", "Telegram", "Zoom", "ffmpeg", "tmux", "Neovim",
            "a PDF reader", "a torrent client", "some package", "a program", "an app"]

# ---------------------------------------------------------------- settings

V_PCT = "A request that gives a percentage must keep it as a percentage."
# key, what it is, unit, exact values, (word for more, word for less), percent steps, plain steps, shares of the scale, vocab, family of near misses
NUMBERS = [
    ("input.sensitivity", "the mouse pointer speed", "", [-0.5, -0.2, 0, 0.2, 0.3, 0.5, 0.8, 1], ("faster", "slower"), [10, 20, 25, 30, 50], [0.1, 0.2], [],
     "People say mouse speed, pointer speed, cursor speed, tracking speed or mouse sensitivity. The scale runs from -1 (slowest) to 1 (fastest) and 0 is the default.", "pointer"),
    ("input.scroll_factor", "the scroll speed of the mouse wheel", "", [0.5, 1, 1.5, 2], ("faster", "slower"), [25, 50], [0.5], [],
     "Every request must mention the mouse or the wheel. 1 is the default.", "scroll"),
    ("input.touchpad.scroll_factor", "the scroll speed of the touchpad", "", [0.3, 0.5, 1, 1.5], ("faster", "slower"), [25, 50], [0.2], [],
     "Every request must mention the touchpad or trackpad. 1 is the default.", "scroll"),
    ("input.repeat_rate", "the keyboard repeat rate, in repeats per second while a key is held", "", [20, 25, 30, 40, 50, 60], ("faster", "slower"), [20, 50], [5, 10], [],
     "People say key repeat rate or key repeat speed.", "repeat"),
    ("input.repeat_delay", "the delay before a held key starts repeating, in milliseconds", " ms", [200, 250, 300, 400, 500, 600], ("longer", "shorter"), [20], [50, 100], [],
     "People say key repeat delay. This is the wait before repeating starts, not how fast it repeats.", "repeat"),
    ("general.gaps_in", "the gaps between windows (the inner gaps)", " pixels", [0, 2, 4, 5, 8, 10, 12, 16, 20], ("bigger", "smaller"), [50, 100], [2, 5], [],
     "Every request must say inner gaps or gaps between windows, so it is clear the gaps at the screen edge are not meant.", "gaps"),
    ("general.gaps_out", "the gaps between the windows and the screen edge (the outer gaps)", " pixels", [0, 5, 10, 15, 20, 30], ("bigger", "smaller"), [50], [5, 10], [],
     "Every request must say outer gaps or gaps at the screen edge, so it is clear the gaps between windows are not meant.", "gaps"),
    ("general.border_size", "the width of window borders", " pixels", [0, 1, 2, 3, 4, 5], ("thicker", "thinner"), [], [1, 2], [],
     "People say border width, border size or border thickness.", "border"),
    ("decoration.rounding", "the corner radius of windows", " pixels", [0, 4, 6, 8, 10, 12, 16, 20], ("rounder", "less round"), [], [2, 4], [],
     "People say corner radius, rounding or rounded corners. A number of pixels is given, which a plain sharp or rounded switch would not need.", "rounding"),
    ("decoration.active_opacity", "the opacity of the focused (active) window", "", [0.7, 0.8, 0.85, 0.9, 0.95, 1], ("more opaque", "more see-through"), [5, 10, 20], [], [80, 90, 95, 100],
     "1 is fully solid. Every request must make clear it is the focused or active window. " + V_PCT, "opacity"),
    ("decoration.inactive_opacity", "the opacity of windows that are not focused (inactive windows)", "", [0.6, 0.7, 0.8, 0.9, 1], ("more opaque", "more see-through"), [5, 10, 20], [], [70, 80, 90, 100],
     "1 is fully solid. Every request must make clear it is the unfocused, inactive or background windows. " + V_PCT, "opacity"),
    ("decoration.dim_strength", "how strongly unfocused windows are dimmed", "", [0.1, 0.2, 0.3, 0.5], ("stronger", "weaker"), [10, 20], [], [20, 30, 50],
     "0 is no dimming and 1 is black. " + V_PCT, "dim"),
    ("decoration.blur.size", "the blur size behind see-through windows", "", [2, 4, 6, 8, 10, 14], ("stronger", "weaker"), [], [2, 4], [],
     "People say blur size, blur radius or blur strength.", "blur"),
    ("decoration.blur.passes", "the number of blur passes", "", [1, 2, 3, 4], ("more", "fewer"), [], [1], [], "More passes make a smoother blur.", "blur"),
    ("decoration.shadow.range", "the size of the shadow under windows", " pixels", [4, 8, 12, 20, 30], ("bigger", "smaller"), [], [4, 8], [],
     "People say shadow size or shadow range.", "shadow"),
    ("scrolling.column_width", "the width of a column in the scrolling layout, as a share of the screen", "", [0.33, 0.5, 0.66, 0.8, 1], ("wider", "narrower"), [10], [0.1], [50, 75, 100],
     "0.5 is half the screen. " + V_PCT, "column"),
    ("cursor.inactive_timeout", "how many seconds the mouse pointer sits still before it hides", " seconds", [0, 2, 3, 5, 10], ("longer", "shorter"), [], [1, 2], [],
     "0 means the pointer never hides.", "cursor"),
    ("cursor.zoom_factor", "the screen zoom (magnifier)", "x", [1, 1.5, 2, 3, 4], ("zoomed in more", "zoomed out"), [], [0.5, 1], [],
     "1 is no zoom. People say zoom in, zoom out or magnify the screen.", "zoom"),
]
# key, what it is, vocab, family of near misses
SWITCHES = [
    ("input.left_handed", "left-handed mouse mode, which swaps the left and right mouse buttons", "", "mouse"),
    ("input.natural_scroll", "natural (reversed) scrolling for the mouse wheel", "Every request must mention the mouse or the wheel.", "natural"),
    ("input.touchpad.natural_scroll", "natural (reversed) scrolling on the touchpad", "People often say only natural scrolling or reverse scrolling, and mean the touchpad.", "natural"),
    ("input.touchpad.tap_to_click", "tap to click on the touchpad", "", "touchpad"),
    ("input.touchpad.tap_and_drag", "tap and drag on the touchpad (tap, then hold and move to drag)", "", "touchpad"),
    ("input.touchpad.disable_while_typing", "turning the touchpad off while typing, so the palm does not move the pointer", "People say disable while typing or palm rejection.", "touchpad"),
    ("input.touchpad.clickfinger_behavior", "two-finger click as right click on the touchpad (and three fingers as middle click)", "", "touchpad"),
    ("input.touchpad.middle_button_emulation", "middle click by pressing left and right buttons together", "", "touchpad"),
    ("input.numlock_by_default", "Num Lock being on at startup", "", "keyboard"),
    ("general.resize_on_border", "resizing windows by dragging their borders with the mouse", "", "window"),
    ("general.snap.enabled", "snapping of floating windows to each other and to screen edges", "", "window"),
    ("general.allow_tearing", "screen tearing, which lowers input lag in full screen games", "", "window"),
    ("decoration.dim_inactive", "dimming of windows that are not focused", "", "dim"),
    ("decoration.blur.enabled", "the blur behind see-through windows", "", "blur"),
    ("decoration.shadow.enabled", "the shadows under windows (drop shadows)", "", "shadow"),
    ("dwindle.preserve_split", "keeping window splits the way they are when windows are resized", "", "window"),
    ("binds.workspace_back_and_forth", "going back to the previous workspace when the key for the current workspace is pressed again", "", "workspace"),
    ("misc.focus_on_activate", "letting an app take focus when it asks for attention", "People say focus stealing.", "window"),
    ("misc.middle_click_paste", "pasting with a middle mouse click", "", "mouse"),
    ("xwayland.force_zero_scaling", "showing XWayland (old X11) apps unscaled so they are sharp, not blurry", "", "scale"),
    ("cursor.hide_on_key_press", "hiding the mouse pointer while typing", "", "cursor"),
    ("cursor.no_warps", "keeping the mouse pointer where it is when focus changes, instead of jumping to the focused window", "", "cursor"),
]
# key, family of near misses, vocab, [(value, what the user wants)]
CHOICES = [
    ("input.accel_profile", "pointer", "People say mouse acceleration or pointer acceleration.", [
        ("flat", "Turn mouse acceleration off, so the pointer moves the same distance at any hand speed (flat profile)."),
        ("adaptive", "Turn mouse acceleration back on (adaptive profile).")]),
    ("input.follow_mouse", "mouse", "", [
        ("on", "Make keyboard focus follow the mouse pointer, so hovering a window focuses it."),
        ("off", "Stop focus from following the mouse pointer, so a window is focused only when clicked (click to focus).")]),
    ("input.touchpad.drag_lock", "touchpad", "", [
        ("on", "Turn on drag lock on the touchpad, so a drag carries on after the finger lifts for a moment."),
        ("off", "Turn off drag lock on the touchpad.")]),
    ("input.touchpad.drag_3fg", "touchpad", "", [
        ("3", "Turn on three-finger drag on the touchpad."),
        ("4", "Turn on four-finger drag on the touchpad."),
        ("off", "Turn off three-finger and four-finger drag on the touchpad.")]),
    ("gesture.workspace_swipe", "touchpad", "", [
        ("3", "Switch workspaces with a three-finger swipe on the touchpad."),
        ("4", "Switch workspaces with a four-finger swipe on the touchpad."),
        ("off", "Turn off swiping between workspaces on the touchpad.")]),
    ("keyboard.caps_lock", "caps", "", [
        ("escape", "Make the Caps Lock key act as Escape."),
        ("ctrl", "Make the Caps Lock key act as a Ctrl key."),
        ("super", "Make the Caps Lock key act as a Super (Windows) key."),
        ("backspace", "Make the Caps Lock key act as Backspace."),
        ("swap_escape", "Swap the Caps Lock and Escape keys with each other."),
        ("swap_ctrl", "Swap the Caps Lock and left Ctrl keys with each other."),
        ("off", "Turn the Caps Lock key off, so it does nothing."),
        ("default", "Make the Caps Lock key a normal Caps Lock again.")]),
    ("keyboard.swap_alt_super", "modswap", "People call Super the Windows key, win or meta.", [
        ("on", "Swap the Alt and Super keys with each other."),
        ("off", "Stop swapping the Alt and Super keys, so they are back in their normal places.")]),
    ("keyboard.swap_ctrl_alt", "modswap", "", [
        ("on", "Swap the left Ctrl and left Alt keys with each other."),
        ("off", "Stop swapping the left Ctrl and left Alt keys, so they are back in their normal places.")]),
    ("keyboard.compose", "compose", "The compose key types accents and symbols by key sequence.", [
        ("ralt", "Make the right Alt key the compose key."),
        ("rsuper", "Make the right Super (Windows) key the compose key."),
        ("rctrl", "Make the right Ctrl key the compose key."),
        ("menu", "Make the Menu key the compose key."),
        ("default", "Put the compose key back to the default.")]),
    ("keyboard.layout_switch", "layout_switch", "This picks the keys that switch between keyboard layouts (languages).", [
        ("both_alts", "Switch keyboard layout by pressing both Alt keys together."),
        ("alt_shift", "Switch keyboard layout with Alt + Shift."),
        ("super_space", "Switch keyboard layout with Super + Space."),
        ("ctrl_shift", "Switch keyboard layout with Ctrl + Shift."),
        ("caps_lock", "Switch keyboard layout with the Caps Lock key.")]),
    ("dwindle.force_split", "window", "", [
        ("left", "Always open new windows on the left (or top) of the split."),
        ("right", "Always open new windows on the right (or bottom) of the split."),
        ("auto", "Let new windows open on the side the mouse pointer is on (the default).")]),
    ("misc.vrr", "vrr", "People say VRR, variable refresh rate, adaptive sync, FreeSync or G-Sync.", [
        ("on", "Turn variable refresh rate on."),
        ("off", "Turn variable refresh rate off."),
        ("fullscreen", "Use variable refresh rate only for full screen windows.")]),
    ("clock.hours", "clock", "This is about the clock in the bar.", [
        ("12", "Show the clock in 12-hour time with AM and PM."),
        ("24", "Show the clock in 24-hour time.")]),
    ("clock.seconds", "clock", "This is about the clock in the bar.", [
        ("on", "Show seconds on the clock."),
        ("off", "Hide the seconds on the clock.")]),
    ("clock.style", "clock", "This is about the clock in the bar.", [
        ("time", "Show only the time on the clock, with no day or date."),
        ("weekday", "Show the day of the week and the time on the clock."),
        ("date", "Show the date (day and month) and the time on the clock."),
        ("iso", "Show the clock as an ISO date and time, like 2026-03-14 09:30.")]),
]
HEX = ["#ff8800", "#00ffaa", "#7aa2f7", "#bb9af7", "#f7768e", "#1e1e2e", "#ffffff", "#33ccff", "#e0af68", "#9ece6a"]
BORDERS = [("general.col.active_border", "the border of the focused (active) window"),
           ("general.col.inactive_border", "the border of windows that are not focused (inactive windows)")]
LAYOUT_NAMES = {
    "us": "US English", "us-intl": "US International", "dvorak": "Dvorak", "colemak": "Colemak", "colemak-dh": "Colemak-DH",
    "workman": "Workman", "gb": "British (UK)", "ie": "Irish", "ca": "Canadian", "au": "Australian", "de": "German", "at": "Austrian German",
    "ch": "Swiss", "fr": "French", "be": "Belgian", "nl": "Dutch", "es": "Spanish", "latam": "Latin American Spanish",
    "pt": "Portuguese", "br": "Brazilian Portuguese", "it": "Italian", "dk": "Danish", "se": "Swedish", "no": "Norwegian",
    "fi": "Finnish", "is": "Icelandic", "pl": "Polish", "cz": "Czech", "sk": "Slovak", "hu": "Hungarian", "ro": "Romanian",
    "hr": "Croatian", "si": "Slovenian", "ee": "Estonian", "lv": "Latvian", "lt": "Lithuanian", "tr": "Turkish", "gr": "Greek",
    "bg": "Bulgarian", "rs": "Serbian", "ru": "Russian", "ua": "Ukrainian", "il": "Hebrew", "ara": "Arabic", "ir": "Persian",
    "in": "Hindi (India)", "th": "Thai", "jp": "Japanese", "kr": "Korean",
}
# (value, how the length of time is said)
IDLE = [("1m", "1 minute"), ("2m", "2 minutes"), ("3m", "3 minutes"), ("5m", "5 minutes"), ("10m", "10 minutes"), ("15m", "15 minutes"),
        ("20m", "20 minutes"), ("30m", "30 minutes (half an hour)"), ("45m", "45 minutes"), ("1h", "1 hour"), ("2h", "2 hours"),
        ("90s", "90 seconds"), ("45s", "45 seconds"), ("90m", "an hour and a half (90 minutes)")]
VOLUMES = [0, 10, 20, 25, 30, 40, 50, 60, 70, 75, 80, 90, 100]
VOLUME_STEPS = [5, 10, 15, 20, 25, 30, 50]

# ---------------------------------------------------------------- keys

# What a key can stand in for: (how people say it, the key or keys sent)
EDITING = [
    ("moves the cursor to the beginning of the line", "HOME"), ("moves the cursor to the end of the line", "END"),
    ("moves the cursor back one word", "CTRL + LEFT"), ("moves the cursor forward one word", "CTRL + RIGHT"),
    ("deletes the word before the cursor", "CTRL + BACKSPACE"), ("deletes the word after the cursor", "CTRL + DELETE"),
    ("scrolls up one page", "PAGEUP"), ("scrolls down one page", "PAGEDOWN"),
    ("jumps to the top of the document", "CTRL + HOME"), ("jumps to the bottom of the document", "CTRL + END"),
    ("copies", "CTRL + C"), ("pastes", "CTRL + V"), ("cuts", "CTRL + X"), ("undoes", "CTRL + Z"), ("redoes", "CTRL + SHIFT + Z"),
    ("selects all", "CTRL + A"), ("saves", "CTRL + S"), ("opens find", "CTRL + F"), ("opens a new tab", "CTRL + T"),
    ("closes the tab", "CTRL + W"), ("reopens the last closed tab", "CTRL + SHIFT + T"), ("goes to the next tab", "CTRL + TAB"),
    ("goes to the previous tab", "CTRL + SHIFT + TAB"), ("reloads the page", "F5"), ("deletes the character after the cursor", "DELETE"),
    ("deletes the character before the cursor", "BACKSPACE"),
]
SENT_KEYS = [("HOME", "Home"), ("END", "End"), ("PAGEUP", "Page Up"), ("PAGEDOWN", "Page Down"), ("LEFT", "left arrow"),
             ("RIGHT", "right arrow"), ("UP", "up arrow"), ("DOWN", "down arrow"), ("ESCAPE", "Escape"),
             ("RETURN", "Enter"), ("BACKSPACE", "Backspace"), ("DELETE", "Delete"), ("TAB", "Tab"), ("INSERT", "Insert"),
             ("SPACE", "Space"), ("F2", "F2"), ("F5", "F5"), ("F11", "F11"), ("F12", "F12"), ("PRINT", "Print Screen")]
REMAP_MODS = [(["CTRL"], 34), (["ALT"], 26), (["SUPER"], 14), (["CTRL", "ALT"], 6), (["CTRL", "SHIFT"], 6), (["ALT", "SHIFT"], 5), (["SUPER", "CTRL"], 4), ([], 5)]
BARE_KEYS = [("F6", "F6"), ("F7", "F7"), ("F8", "F8"), ("F9", "F9"), ("F10", "F10"), ("F12", "F12"), ("INSERT", "Insert"), ("MENU", "the Menu key"), ("PRINT", "Print Screen")]
V_REMAP = ("This is a key remap: one key combo presses another key. People say remap, map, make X act as Y, X should send Y, "
           "or just X goes to the beginning of the line. Both key combos, or the first combo and what it should do, must be clear in the request.")

DO_SAY = {
    "close-window": "closes the active window", "close-all-windows": "closes every window", "fullscreen": "makes the active window full screen",
    "maximize": "maximizes the active window (full width, bar still shown)", "toggle-floating": "toggles the active window between floating and tiled",
    "toggle-split": "toggles the direction of the window split (side by side or stacked)", "pop-window": "pops the active window out (floating and pinned on top)",
    "minimize": "minimizes the active window", "focus-left": "moves focus to the window on the left", "focus-right": "moves focus to the window on the right",
    "focus-up": "moves focus to the window above", "focus-down": "moves focus to the window below", "swap-left": "moves (swaps) the active window to the left",
    "swap-right": "moves (swaps) the active window to the right", "swap-up": "moves (swaps) the active window up", "swap-down": "moves (swaps) the active window down",
    "wider": "makes the active window wider", "narrower": "makes the active window narrower", "taller": "makes the active window taller",
    "shorter": "makes the active window shorter", "next-window": "focuses the next window (cycles through windows)", "previous-window": "focuses the previous window",
    "next-workspace": "goes to the next workspace", "previous-workspace": "goes to the previous workspace", "last-workspace": "goes back to the workspace used last",
    "next-monitor": "moves focus to the next monitor", "previous-monitor": "moves focus to the previous monitor",
    "window-to-left-monitor": "moves the active window to the monitor on the left", "window-to-right-monitor": "moves the active window to the monitor on the right",
    "scratchpad": "shows or hides the scratchpad", "window-to-scratchpad": "sends the active window to the scratchpad", "toggle-group": "groups or ungroups windows (tabbed group)",
    "cycle-layout": "switches the workspace to the next layout", "color-picker": "opens the color picker", "show-keybindings": "shows the list of keybindings",
    "play-pause": "plays or pauses the music", "next-track": "skips to the next track", "previous-track": "goes back to the previous track",
}
V_DO = ("People may call the Super key super, win, windows key, meta or mod. They may write combos as super+shift+e, Super Shift E, win-e, or in words. "
        "This makes a keyboard shortcut. It does not do the thing right now.")

# ---------------------------------------------------------------- names copied from the request

BACKGROUNDS = [
    "sunset.jpg", "mountains.png", "wall.png", "forest.jpg", "beach.webp", "city-night.jpg", "IMG_2041.jpg", "DSC_0193.JPG", "wallpaper.png",
    "tokyo.jpg", "space.png", "nebula.jpg", "cat.jpeg", "minimal-dark.png", "rain.gif", "waves.mp4", "~/Pictures/wall.png",
    "~/Pictures/Wallpapers/alps.jpg", "~/Downloads/ocean.jpg", "~/Pictures/family.jpg", "~/Downloads/wallhaven-8x9k2y.png", "/home/sam/Pictures/desert.jpg",
    "~/wallpapers/gruvbox_forest.png", "~/Pictures/Screenshots/shot.png", "/usr/share/backgrounds/default.png", "~/Downloads/photo-1502.jpeg",
    "Tokyo Sunset", "Blue Mountains", "Northern Lights", "forest", "mountains", "the lake", "Milky Way", "Misty Forest", "Golden Gate",
    "aurora", "nebula", "Night City", "Pink Clouds", "Lone Tree", "waterfall", "Old Bridge", "Desert Dunes", "black", "Kanagawa Wave", "Snowy Peak",
]
V_BG = "People say background, wallpaper, desktop background or desktop picture."
THEME_REPOS = [
    "https://github.com/bjarneo/omarchy-pina-theme", "https://github.com/JaxonWright/omarchy-midnight-theme", "https://github.com/tahayvr/omarchy-sunset-drive-theme",
    "https://github.com/catlee/omarchy-snow-theme", "https://github.com/dotsilva/omarchy-purplewave-theme", "https://github.com/ryrobes/omarchy-synthwave84-theme",
    "https://github.com/monoooki/omarchy-aura-theme.git", "https://github.com/hipsterusername/omarchy-milkmatcha-light-theme", "https://github.com/euandeas/omarchy-flexoki-dark-theme",
    "https://github.com/perfektnacht/omarchy-shadesofjade-theme", "https://github.com/abhijeet-swami/omarchy-ash-theme.git", "https://github.com/atif-1402/omarchy-rose-of-dune-theme",
    "https://github.com/hoblin/omarchy-cobalt2-theme", "https://github.com/Grey-007/fireside", "https://github.com/RiO7MAKK3R/omarchy-neo-sploosh-theme",
    "https://gitlab.com/lunar/omarchy-eclipse-theme", "https://codeberg.org/ferris/omarchy-rustacean-theme.git", "https://github.com/vale/omarchy-void-theme",
    "https://github.com/OldJobobo/omarchy-arc-blueberry-theme", "https://github.com/bjarneo/omarchy-futurism-theme", "https://github.com/maxx/omarchy-solarized-osaka-theme",
    "https://github.com/nyx/omarchy-crimson-gold-theme.git", "https://github.com/kwame/omarchy-ember-theme", "https://github.com/ito/omarchy-sakura-theme",
]

# ---------------------------------------------------------------- questions and handoffs

ASK = {
    "border_color": ("Which color?", "The user wants the window border color changed but names no color.", [
        "change the window border color", "a different border color", "recolor the active window border", "the border color is ugly"]),
    "kb_layout": ("Which keyboard layout?", "The user wants a keyboard layout changed or added but names no language or layout.", [
        "change the keyboard layout", "add another keyboard layout", "switch keyboard language", "a second keyboard language"]),
    "caps": ("Escape, Ctrl, Super or Backspace?", "The user wants the Caps Lock key to do something else but does not say what.", [
        "remap caps lock", "make caps lock useful", "change what caps lock does", "caps lock should be another key"]),
    "idle_time": ("After how long?", "The user wants the automatic lock or screensaver time changed but gives no time.", [
        "change when the screen locks", "change the auto-lock time", "set the screensaver timeout", "lock sooner when idle",
        "wait longer before the screensaver"]),
    "bg_which": ("Which image?", "The user wants their own picture as the background but does not name or point to one.", [
        "set a wallpaper from a file", "use my own picture as the wallpaper", "set a custom background image", "use a photo as the desktop background"]),
    "clock": ("12-hour, 24-hour, with seconds or with the date?", "The user wants the bar clock's format changed but does not say how.", [
        "change the clock format", "the clock should look different", "customize the clock in the bar", "change how the time is shown"]),
    "pointer_speed": ("Faster or slower?", "The user wants the mouse pointer speed changed but gives no direction or value.", [
        "change the mouse speed", "adjust the pointer speed", "change the mouse sensitivity", "fix the cursor speed"]),
    "remap_to": ("What should it do?", "The user names a key to remap or rebind but does not say what it should do.", [
        "remap Ctrl + A", "change what Alt + F does", "remap F9 to something else", "remap the Insert key", "make Ctrl + E do something else"]),
    "start_what": ("Which app?", "The user wants something started at login but names no app.", [
        "start an app at login", "add something to autostart", "launch a program on startup"]),
}
HANDOFF = {
    "bind2": ("Makase cannot bind that.", "The user wants a keybinding Makase cannot make.", [
        "bind Super + K to run a shell script", "bind a mouse button to close windows", "make a key that types my email address",
        "bind a key to paste the date", "reset all keybindings to default", "bind a key to run a command in the terminal",
        "bind a key to open a folder", "bind a key to open ~/notes.md", "make a double tap of Shift do something",
        "bind a key to a macro of several key presses", "bind the mouse side button", "make holding a key do something different from tapping it",
        "bind a key to type a snippet of text", "bind a key to run ~/bin/backup.sh"]),
    "nocmd2": ("Makase has no command for that.", "The user wants a system or desktop change that Makase has no command for.", [
        "rotate the screen", "change the cursor theme", "change the icon theme", "set the screen resolution to 1920x1080", "set the night light to 3500 K",
        "set the refresh rate to 144 Hz",
        "move this window to workspace 3 right now", "set up a VPN", "turn on the firewall", "change the hostname", "add a user account",
        "make the bar taller", "remove the clock from the bar", "set the battery charge limit to 80 percent",
        "turn off Wi-Fi", "airplane mode", "change the notification position", "set the default PDF viewer", "set the default file manager",
        "make the dock bigger", "set the number of workspaces to 6", "set brightness to 0 percent", "remind me in three days to renew the domain",
        "turn on the keyboard backlight at 50 percent", "set the keyboard backlight color to red", "set the animation speed",
        "change the terminal's font size only", "undo a change from last week", "set a different wallpaper per monitor",
        "change the mouse cursor size", "make notifications stay longer", "change the color of the bar", "set the terminal opacity only",
        "change the system sounds", "set the microphone volume to 70 percent", "schedule the night light for sunset", "change the dock icon size"]),
}

# Older commands that sit close to a new item, by the item's `sib`. A line-up shows some of them.
NEAR = {
    "volume": ("audio",), "gaps": ("window",), "rounding": ("window",), "opacity": ("window",), "dim": ("window",), "blur": ("window",),
    "shadow": ("window",), "border": ("window",), "border_color": ("window",), "touchpad": ("device",), "natural": ("device",),
    "idle": ("power",), "clock": ("bar",), "zoom": ("scale", "text"), "window": ("window", "layout"), "column": ("layout",),
    "workspace": ("layout",), "system.suspend": ("power",), "system.hibernate": ("power",), "trigger.capture": ("capture",),
    "appearance.theme": ("theme",), "appearance.background": ("theme",), "bg": ("theme",), "themeinstall": ("theme",),
    "themeremove": ("theme",), "start": (), "dock": ("dock",), "layout": (), "cursor": (), "pointer": (), "repeat": (),
}

# ---------------------------------------------------------------- items


def number_text(value):
    return str(int(value)) if float(value) == int(value) else str(value)


def _chord(mods, key):
    return " + ".join(list(mods) + [key])


def add_items(add, spec, seed=31):
    rng = random.Random(seed)
    routes = {route: (label, confirm) for route, label, confirm in spec.POLICY["routes"]}

    def keys(mod_sets=None):
        mods = spec.weighted(rng, mod_sets or spec.MOD_SETS)
        key, spoken = rng.choice(spec.KEYS)
        return mods, key, spoken

    # ---- commands
    for argv, group, desc, vocab in FIXED:
        add("cmd." + ".".join(argv), "cmd", group, wire.render(wire.cmd(*argv)), desc, vocab, rounds=5, plain=2, family="cmd2", sib=group)
    for scale in SCALES:
        add(f"scale.{scale}", "cmd", "scale", wire.render(wire.cmd("hyprland", "monitor", "scaling", scale)),
            f"Set the display scaling to exactly {scale} ({scale}x, or {round(float(scale) * 100)} percent).",
            "This is about the whole screen, not only text. The number must appear in the request.", rounds=2, plain=1, family="scale", sib="scale")

    # ---- the menu
    for route, (label, _) in routes.items():
        parts = label.split(" > ")
        if route in ROUTE_DESC:
            desc = ROUTE_DESC[route]
        else:
            verb = "Install" if parts[0] == "Install" else "Remove (uninstall)"
            leaf = parts[-1] if parts[-1].isascii() else re.sub(r"\s*\([^)]*\)$", "", parts[-1])
            shape = "the {} development tools" if "Development" in parts else ROUTE_KINDS.get(parts[-2], "{}")
            desc = f"{verb} {shape.format(leaf)}."
        shown = re.sub(r"\s*\([^)]*\)$", "", label) if not label.isascii() else label
        add(f"menu.{route}", "cmd", "menu", wire.render(wire.cmd("menu", "summon", route)), desc,
            f"In the Omarchy menu this is {shown}. {ROUTE_VOCAB.get(route, '')}".strip(), rounds=2, family="menu", sib=".".join(route.split(".")[:2]))
    for j, name in enumerate(PACKAGES):
        add(f"menu.install.package.named.{j}", "cmd", "menu", wire.render(wire.cmd("menu", "summon", "install.package")),
            "Install a software package that has no menu entry of its own.", f"Base every request on this idea: install {name}.", rounds=1, family="menu", sib="install.package", topic=f"install {name}")
        if j % 2 == 0:
            add(f"menu.remove.package.named.{j}", "cmd", "menu", wire.render(wire.cmd("menu", "summon", "remove.package")),
                "Remove (uninstall) a software package that has no menu entry of its own.", f"Base every request on this idea: uninstall {name}.", rounds=1, family="menu", sib="remove.package", topic=f"uninstall {name}")
    for j, topic in enumerate(["update the system", "upgrade all packages", "update Omarchy", "check for updates and install them", "run a system upgrade",
                               "update my apps", "get the latest Omarchy version", "install updates"]):
        add(f"menu.update.omarchy.named.{j}", "cmd", "menu", wire.render(wire.cmd("menu", "summon", "update.omarchy")),
            ROUTE_DESC["update.omarchy"], f"Base every request on this idea: {topic}.", rounds=1, family="menu", sib="update.omarchy", topic=topic)

    # ---- settings
    def set_item(key, slug, to, desc, vocab, sib, rounds=2, plain=0, **extra):
        add(f"set.{key}.{slug}", "set", key, wire.render(wire.setting(key, to)), desc, vocab, rounds=rounds, plain=plain, family="set", sib=sib, to=str(to), **extra)

    for key, what, unit, exact, (more, less), percents, steps, shares, vocab, sib in NUMBERS:
        for value in exact:
            text = number_text(value)
            set_item(key, text, text, f"Set {what} to exactly {text}{unit}.", vocab + f" The number {text} must appear in the request.", sib)
        for share in shares:
            set_item(key, f"{share}pct", f"{share}%", f"Set {what} to {share} percent.", vocab + f" The request must say {share} percent or {share}%.", sib)
        set_item(key, "up", "up", f"Make {what} {more}. No number or amount is given.", vocab, sib, rounds=3, plain=1)
        set_item(key, "down", "down", f"Make {what} {less}. No number or amount is given.", vocab, sib, rounds=3, plain=1)
        for percent in percents:
            set_item(key, f"up{percent}pct", f"up {percent}%", f"Make {what} {more} by {percent} percent.", vocab + f" The request must say {percent} percent or {percent}%.", sib)
            set_item(key, f"down{percent}pct", f"down {percent}%", f"Make {what} {less} by {percent} percent.", vocab + f" The request must say {percent} percent or {percent}%.", sib)
        for step in steps:
            text = number_text(step)
            set_item(key, f"up{text}", f"up {text}", f"Make {what} {more} by {text}{unit}.", vocab + f" The amount {text} must appear, and not as a percentage.", sib, rounds=1)
            set_item(key, f"down{text}", f"down {text}", f"Make {what} {less} by {text}{unit}.", vocab + f" The amount {text} must appear, and not as a percentage.", sib, rounds=1)
        set_item(key, "reset", "reset", f"Put {what} back to the default, undoing an earlier change.", vocab, sib, rounds=1)

    # Gaps with no word about inner or outer change both.
    def both(to):
        return wire.render([wire.setting("general.gaps_in", to), wire.setting("general.gaps_out", to)])

    v_gaps = "The request says only gaps or window gaps. It does not say inner, outer, between windows or screen edge, so both kinds of gap change."
    for value in [0, 2, 4, 5, 8, 10, 12, 15, 20]:
        add(f"set.gaps.{value}", "set", "gaps", both(value), f"Set the window gaps to exactly {value} pixels.", v_gaps + f" The number {value} must appear in the request.",
            rounds=2, family="set", sib="gaps", to=str(value))
    add("set.gaps.up", "set", "gaps", both("up"), "Make the window gaps bigger. No number is given.", v_gaps, rounds=3, plain=1, family="set", sib="gaps", to="up")
    add("set.gaps.down", "set", "gaps", both("down"), "Make the window gaps smaller, without removing them. No number is given.", v_gaps, rounds=3, plain=1, family="set", sib="gaps", to="down")

    # Opacity with no word about which windows changes all of them.
    v_all = ("The request says only window opacity, or how see-through windows are. It does not say active, focused, inactive or unfocused, "
             "so all windows change. " + V_PCT)
    for share in (60, 70, 75, 80, 85, 90, 95, 100):
        to = f"{share}%"
        add(f"set.opacity.{share}", "set", "opacity", wire.render([wire.setting("decoration.active_opacity", to), wire.setting("decoration.inactive_opacity", to)]),
            f"Set the opacity of windows to {share} percent.", v_all + f" The request must say {share} percent or {share}%.", rounds=2, family="set", sib="opacity", to=to)

    for key, what, vocab, sib in SWITCHES:
        set_item(key, "on", "on", f"Turn on {what}.", vocab, sib, rounds=3)
        set_item(key, "off", "off", f"Turn off {what}.", vocab, sib, rounds=3)
        set_item(key, "toggle", "toggle", f"Toggle {what}. The user does not say whether it should end up on or off.", vocab, sib, rounds=1)
    for key, sib, vocab, values in CHOICES:
        for to, desc in values:
            set_item(key, to, to, desc, vocab, sib, rounds=3)

    for key, what in BORDERS:
        other = "inactive, unfocused or background" if "inactive" in key else "focused or active"
        vocab = f"Every request must make clear it is the border of the {other} window, and must name the color."
        for color in spec.POLICY["colors"]:
            set_item(key, color, color, f"Make {what} {color}.", vocab, "border_color", rounds=1)
        for code in HEX:
            set_item(key, code[1:], code, f"Make {what} the color {code}.", vocab + f" Every request must contain the exact code {code}.", "border_color", rounds=1, must=[code])
    # With no word about which window, the border meant is the focused one's.
    for color in spec.POLICY["colors"]:
        set_item("general.col.active_border", f"plain.{color}", color, f"Make the window border {color}.",
                 "The request says only window border or border color and names the color. It does not say active, focused, inactive or unfocused.", "border_color", rounds=1)

    for code, name in LAYOUT_NAMES.items():
        vocab = f"People name the language or the layout, or use the code {code}."
        set_item("input.kb_layout", code, code, f"Change the keyboard layout to {name}, replacing the current one.", vocab, "layout", rounds=2)
        set_item("input.kb_layout", f"add.{code}", f"+{code}", f"Add {name} as an extra keyboard layout, keeping the current one too.",
                 vocab + " The request must make clear the layout is added as a second one, not swapped in.", "layout", rounds=2)
        if code not in ("us",) and rng.random() < 0.4:
            set_item("input.kb_layout", f"drop.{code}", f"-{code}", f"Remove the {name} keyboard layout, keeping the others.", vocab, "layout", rounds=1)

    for to, said in IDLE:
        set_item("idle.lock", to, to, f"Lock the screen automatically after {said} without activity.",
                 "People say auto-lock, lock timeout or lock after. The length of time must appear in the request.", "idle", rounds=2)
        set_item("idle.screensaver", to, to, f"Start the screensaver automatically after {said} without activity.",
                 "The request must say screensaver. The length of time must appear in the request.", "idle", rounds=2)

    for level in VOLUMES:
        said = {0: "0 percent (silent)", 100: "100 percent (the maximum)", 50: "50 percent (half)"}.get(level, f"{level} percent")
        set_item("audio.volume", str(level), f"{level}%", f"Set the volume to exactly {said}.", "The exact level must be clear from the request.", "volume", rounds=3, plain=1)
    for step in VOLUME_STEPS:
        set_item("audio.volume", f"up{step}", f"up {step}%", f"Turn the volume up by {step} percent.", f"The number {step} must appear in the request.", "volume", rounds=2)
        set_item("audio.volume", f"down{step}", f"down {step}%", f"Turn the volume down by {step} percent.", f"The number {step} must appear in the request.", "volume", rounds=2)

    # ---- one key presses another
    def remap_item(name, src, src_said, chord, what, rounds=2):
        add(f"remap.{name}", "bind", "remap", wire.render(wire.remap(src, chord)), f"Remap a key: pressing {src_said} {what}.", V_REMAP,
            rounds=rounds, family="remap", sib=chord, act=chord, chords=[src, chord], said=src_said, tmpl="Remap a key: pressing {keys} " + what + ".")

    def source():
        mods = spec.weighted(rng, REMAP_MODS)
        if not mods:
            key, spoken = rng.choice(BARE_KEYS)
        else:
            key, spoken = rng.choice([(c, c) for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ"] * 3 + spec.NAMED_KEYS)
        return _chord(mods, key), spec.say_keys(mods, spoken)

    n = 0
    for what, chord in EDITING:
        for _ in range(4):
            src, src_said = source()
            if src != chord:
                remap_item(n, src, src_said, chord, what + " (it sends " + chord.replace(" + ", "+").title().replace("Pageup", "Page Up").replace("Pagedown", "Page Down") + ")")
                n += 1
    for _ in range(110):
        src, src_said = source()
        key, said = rng.choice(SENT_KEYS)
        mods = rng.choice([[], [], [], ["CTRL"], ["SHIFT"], ["ALT"], ["CTRL", "SHIFT"]])
        chord = _chord(mods, key)
        if src != chord:
            remap_item(n, src, src_said, chord, f"acts as {spec.say_keys(mods, said)}", rounds=1)
            n += 1

    # ---- keys for window actions
    names = list(DO_SAY) + [f"workspace-{i}" for i in range(1, 11)] + [f"window-to-workspace-{i}" for i in range(1, 11)]
    assert set(names) == set(spec.POLICY["do"]), set(names) ^ set(spec.POLICY["do"])
    for name in names:
        if name.startswith("workspace-"):
            does = f"switches to workspace {name.rsplit('-', 1)[1]}"
        elif name.startswith("window-to-workspace-"):
            does = f"moves the active window to workspace {name.rsplit('-', 1)[1]}"
        else:
            does = DO_SAY[name]
        for j in range(3 if name in DO_SAY else 2):
            mods, key, spoken = keys()
            add(f"do.{name}.{j}", "bind", "do", wire.render(wire.do(_chord(mods, key), name)), f"Make a keyboard shortcut: {spec.say_keys(mods, spoken)} {does}.", V_DO,
                rounds=2 if name in DO_SAY else 1, family="do", sib=name.rsplit("-", 1)[0], act=name, keys=[mods, key, spoken], tmpl="Make a keyboard shortcut: {keys} " + does + ".")

    # ---- keys for commands
    runnable = [(argv, desc) for argv, _, desc, _ in spec.FIXED + FIXED if argv[0] not in ("reminder", "system") or argv == ["system", "lock"]]
    runnable += [(["theme", "set", theme], f'Switch the theme to "{theme}".') for theme in spec.STOCK_THEMES[::3]]
    runnable += [(["menu", "summon", route], ROUTE_DESC[route]) for route in (
        "system.suspend", "trigger.capture.screenrecord", "trigger.capture.color", "trigger.capture.text", "appearance.theme",
        "appearance.background", "learn.keybindings", "update.omarchy", "trigger.share.file", "setup.monitors")]
    runnable += [(["brightness", "display", f"{n}%"], f"Set the screen brightness to {n} percent.") for n in (20, 50, 100)]
    for j, (argv, desc) in enumerate(runnable):
        mods, key, spoken = keys()
        if argv[0] == "shell":
            # A key that opens a panel is a `panel` binding. One way to say it is enough.
            continue
        said = desc[0].lower() + desc[1:]
        extra = {"theme": argv[2]} if argv[:2] == ["theme", "set"] else {}
        add(f"run.{j}", "bind", "run", wire.render(wire.run(_chord(mods, key), *argv)),
            f"Make a keyboard shortcut. Pressing {spec.say_keys(mods, spoken)} should do this: {said}", V_DO, rounds=1, family="run", sib=argv[0], act=" ".join(argv),
            keys=[mods, key, spoken], tmpl="Make a keyboard shortcut. Pressing {keys} should do this: " + said, **extra)

    # ---- take a shortcut away
    for j in range(110):
        mods, key, spoken = keys()
        add(f"unbind.{j}", "unbind", "unbind", wire.render(wire.unbind(_chord(mods, key))),
            f"Remove the keyboard shortcut on {spec.say_keys(mods, spoken)}, so those keys do nothing. Nothing else is bound to them.",
            "People may call the Super key super, win, windows key, meta or mod. People say unbind, remove, disable, delete or turn off the shortcut.",
            rounds=1, family="unbind", sib="unbind", act="unbind", keys=[mods, key, spoken],
            tmpl="Remove the keyboard shortcut on {keys}, so those keys do nothing. Nothing else is bound to them.")

    # ---- names the reply copies out of the request
    for name, command in spec.APPS:
        add(f"start.{command}", "start", "start", wire.render(wire.start(command)), f"Start {name} automatically every time the user logs in.",
            f"People say autostart, start at login, launch on startup or open on boot. Every request must contain the name {name}.",
            rounds=1, family="start", sib="start", swap=[name, "app"], near=[f"dock.pin.{command}"])
    for j, (name, command) in enumerate(spec.APPS[:44]):
        if command in ("code", "element-desktop", "telegram-desktop", "ghb", "xournalpp"):
            continue
        add(f"dock.pin.{command}", "cmd", "dock", wire.render(wire.cmd("dock", "pin", command)), f"Pin {name} to the dock, so its icon stays there.",
            f"{spec.V_DOCK} Every request must contain the name {name}.", rounds=1, family="dockpin", sib="dock", swap=[name, "app"],
            near=[f"dock.unpin.{command}", f"start.{command}"])
        if j % 2 == 0:
            add(f"dock.unpin.{command}", "cmd", "dock", wire.render(wire.cmd("dock", "unpin", command)), f"Unpin {name} from the dock, removing its icon.",
                f"{spec.V_DOCK} Every request must contain the name {name}.", rounds=1, family="dockpin", sib="dock", swap=[name, "app"],
                near=[f"dock.pin.{command}"])
    for j, name in enumerate(BACKGROUNDS):
        where = "the file" if "." in name or "/" in name else "the picture called"
        add(f"bg.{j}", "cmd", "background", None, f"Set the desktop background to {where} {name}.",
            f"{V_BG} Every request must contain exactly this, spelled and capitalized the same way: {name}", rounds=2, family="bg", sib="bg", media=name, must=[name], near=["cmd.theme.bg.next", "menu.appearance.background", "menu.install.style.background"])
    for j, link in enumerate(THEME_REPOS):
        add(f"theme.install.{j}", "cmd", "theme", wire.render(wire.cmd("theme", "install", link)), f"Install the Omarchy theme from the repository at {link}.",
            f"Every request must contain the exact address {link}", rounds=1, family="themeinstall", sib="themeinstall", must=[link], link=link, near=["menu.install.style.theme", "menu.update.themes"])
    for theme in spec.THEMES[::2]:
        add(f"theme.remove.{theme}", "cmd", "theme", wire.render(wire.cmd("theme", "remove", theme)), f'Remove (delete, uninstall) the theme "{theme}" from this machine.',
            "The user may type the theme name in lowercase or shortened, but it must still clearly be this theme. The request must be about removing the theme, not switching to it.",
            rounds=1, family="themeremove", sib="themeremove", theme=theme, near=[f"theme.{theme}", "menu.remove.theme"])

    for name, (question, desc, topics) in ASK.items():
        for j, topic in enumerate(topics):
            add(f"ask.{name}.{j}", "ask", name, wire.render(wire.ask(question)), desc, f"Base every request on this idea: {topic}.", rounds=3, topic=topic)
    for name, (reason, desc, topics) in HANDOFF.items():
        for j, topic in enumerate(topics):
            add(f"handoff.{name}.{j}", "handoff", name, wire.render(wire.handoff(reason)), desc, f"Base every request on this idea: {topic}.", rounds=2, topic=topic)
