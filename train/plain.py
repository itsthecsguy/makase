"""Short things people type, written by hand.

The teacher writes full sentences that name the setting: "please lower the
volume one notch". People also type "quieter", "too bright" and "new
wallpaper", and a model that never saw those asks a question instead of
acting. This file lists them per command. build.py adds them to the teacher's
rows and drops any that also sit in a hand test.

The second half writes requests from patterns for the things a teacher item
cannot pin down: a key remap aimed at any key, a background by any name, a
number for any setting.
"""

import more
import spec
import wire

COMMANDS = {
    "cmd.audio.output.volume.raise": "louder|turn it up|vol up|crank it up|make it louder|more volume|raise volume|"
    "increase the volume|bump the volume|sound up|turn up the sound|a bit louder|too quiet|i can't hear it, turn it up|"
    "turn the volume up|up the volume",
    "cmd.audio.output.volume.lower": "quieter|turn it down|volume down|vol down|less volume|make it quieter|lower volume|"
    "decrease the volume|sound down|turn down the sound|a bit quieter|too loud|softer|it's too loud, turn it down|"
    "drop the volume|reduce the volume|not so loud|turn the volume down|bring the volume down",
    "cmd.audio.output.volume.mute-toggle": "mute it|mute sound|mute the sound|sound off|sound on|kill the sound|mute audio|"
    "unmute audio|mute speakers|sound back on|unmute sound|mute everything|toggle sound",
    "cmd.audio.input.mute": "mute mic|mic mute|mute my microphone|unmute mic|toggle mic|mic off|mic on|microphone off|"
    "turn off my mic|toggle the microphone|unmute my microphone",
    "cmd.brightness.display.+10%": "brighter screen|screen brighter|more brightness|brightness up|turn up the brightness|"
    "too dark|it's too dark|increase brightness|raise the brightness|a bit brighter|make the screen brighter|"
    "lighter screen|bump brightness|turn the brightness up",
    "cmd.brightness.display.10%-": "dimmer|darker|dim|dim the screen|darker display|screen darker|less brightness|"
    "brightness down|turn down the brightness|too bright|it's too bright|decrease brightness|lower the brightness|"
    "a bit dimmer|make the screen darker|dim it|screen dimmer|turn the brightness down",
    "cmd.brightness.keyboard.up": "keyboard brighter|kbd backlight up|keys brighter|brighter keys|backlight up",
    "cmd.brightness.keyboard.down": "keyboard dimmer|kbd backlight down|dim the keys|backlight down|dimmer keys",
    "cmd.brightness.keyboard.off": "keyboard light off|kbd backlight off|turn off keyboard backlight|no keyboard backlight|"
    "backlight off",
    "cmd.system.reboot": "restart computer|restart the pc|restart my laptop|reboot the machine|restart the system|"
    "reboot now|reboot the laptop|restart this machine|restart the whole computer|restart pc|reboot system|"
    "restart laptop|restart my machine|reboot my computer|do a reboot|restart my computer now|reboot pc",
    "cmd.system.shutdown": "shutdown|power off|shut it down|shut down the computer|turn off the laptop|poweroff|"
    "switch off the computer|shut the machine down|power off now|turn the pc off|shut down now|turn off my computer",
    "cmd.system.logout": "logout|log me out|sign me out|end session|log off|logoff|exit session|log out now|sign off",
    "cmd.system.lock": "lock screen|lock it|lock the pc|lock my screen|lock the laptop|lock up|screen lock|"
    "lock computer|lock now|lock this machine|lock the session",
    "cmd.theme.bg.next": "next wallpaper|change wallpaper|change the wallpaper|different wallpaper|another wallpaper|"
    "next background|new background|change the background|change background|different background|another background|"
    "cycle wallpaper|switch wallpaper|swap the wallpaper|next bg|new bg|change the desktop background|"
    "give me a different wallpaper|rotate the wallpaper|next background image|new desktop picture|"
    "different background image|i'm tired of this wallpaper|other wallpaper",
    "cmd.toggle.nightlight": "night light|toggle night light|night light on|turn off night light|warm screen|"
    "warmer colors|blue light filter|toggle the blue light filter|night shift|disable night light|enable nightlight|"
    "nightlight on|nightlight off",
    "cmd.toggle.notification.silencing": "do not disturb|dnd on|dnd off|toggle dnd|silence notifications|"
    "no notifications|stop notifications|notifications off|notifications back on|turn off do not disturb|"
    "pause notifications|hide notifications|unmute notifications|turn notifications back on|do not disturb off",
    "cmd.hyprland.window.gaps.toggle": "gaps|toggle gaps|gaps on|no gaps|remove gaps|window gaps off|turn off gaps|"
    "turn gaps back on|toggle window gaps|kill the gaps|bring back the gaps|hide gaps|show gaps|disable gaps|enable gaps",
    "cmd.toggle.bar": "hide bar|show bar|show the bar|bar off|bar on|no bar|bring back the bar|toggle the top bar|"
    "hide waybar|show waybar|get rid of the bar|bar back please|hide the panel|show the panel",
    "cmd.toggle.animations.on": "animations on|turn on animations|bring back animations|animations back on|"
    "i want animations again|animations back|turn animations back on",
    "cmd.toggle.animations.off": "animations off|no animations|disable animations|kill animations|stop the animations|"
    "without animations",
    "cmd.toggle.animations": "animations toggle|flip animations",
    "cmd.toggle.touchpad.on": "touchpad on|enable touchpad|trackpad on|turn on the trackpad|touchpad back on|"
    "i need the touchpad again",
    "cmd.toggle.touchpad.off": "disable the touchpad|trackpad off|turn off the trackpad|no touchpad|kill the touchpad",
    "cmd.toggle.touchpad": "toggle touchpad|toggle the trackpad",
    "cmd.bluetooth.power.on": "bt on|enable bluetooth|turn bluetooth on|switch on bluetooth|bluetooth back on",
    "cmd.bluetooth.power.off": "bt off|disable bluetooth|turn bluetooth off|kill bluetooth|no bluetooth",
    "cmd.bluetooth.power.toggle": "toggle bt|bluetooth toggle",
    "cmd.toggle.idle.stay-awake": "stay awake|keep awake|don't sleep|no sleep|caffeine|caffeinate|keep the screen on|"
    "don't go idle|never sleep|prevent sleep|keep the laptop awake|don't lock when idle|"
    "stop the screen from turning off",
    "cmd.toggle.idle.allow-idle": "allow sleep|allow idle|sleep normally again|let it sleep|stop staying awake|"
    "caffeine off|idle again|turn off stay awake|you can sleep again|go idle normally",
    "cmd.launch.screensaver": "start screensaver|show the screensaver|screensaver on|run the screensaver|"
    "launch screensaver|screensaver now",
    "cmd.restart.wifi": "restart wi-fi|wifi restart|reset wifi|restart the wifi|wifi is broken, restart it|"
    "bounce wifi|restart wireless",
    "cmd.restart.bluetooth": "bluetooth restart|restart bt|reset bluetooth|restart the bluetooth service",
    "cmd.restart.audio": "restart audio|audio restart|restart sound|reset audio|restart pipewire|"
    "sound is broken, restart audio|restart the audio service|no audio, restart it",
    "cmd.restart.shell": "restart shell|shell restart|restart the desktop shell|restart quickshell|reload shell",
    "cmd.reminder.show": "reminders|show reminders|my reminders|list reminders|what reminders are set|"
    "pending reminders|see reminders|any reminders?",
    "cmd.reminder.clear": "clear reminders|delete reminders|remove all reminders|cancel reminders|cancel my reminders|"
    "drop all reminders|wipe reminders",
    "cmd.display.text.size.reset": "default text size|text size default|normal text size|text back to normal|"
    "reset font size|undo the text size",
    "cmd.dock.autohide.on": "autohide dock|dock autohide|auto-hide the dock|hide the dock automatically|"
    "dock autohide on|make the dock hide|dock should auto hide",
    "cmd.dock.autohide.off": "dock always visible|dock autohide off|stop auto-hiding the dock|don't hide the dock|"
    "always show the dock|pin the dock|keep the dock showing",
    "cmd.hyprland.corners.rounded": "round corners|rounded|rounder windows|soft corners|curved corners",
    "cmd.hyprland.corners.sharp": "square corners|no rounding|pointy corners|straight corners|corners sharp",
    "cmd.hyprland.corners.theme": "theme corners|corners from the theme|default corners|reset corners|"
    "corners back to the theme",
    "cmd.hyprland.window.transparency.opaque": "opaque windows|solid windows|no transparency|turn off transparency|"
    "windows not see-through",
    "cmd.hyprland.window.transparency.transparent": "see through windows|make windows transparent|transparency on|"
    "windows transparent",
    "cmd.hyprland.window.transparency.glassy": "glass windows|frosted windows|blurry glass windows|blur the windows",
    "cmd.bar.background.opaque": "opaque bar|solid bar|bar solid",
    "cmd.bar.background.glassy": "glassy bar|blurred bar|bar glassy",
    "cmd.bar.background.none": "bar no background|bar background off|no bar background",
    "cmd.hyprland.monitor.scaling.up": "scale up|bigger ui|make everything bigger|increase scaling|display scale up|"
    "everything is tiny",
    "cmd.hyprland.monitor.scaling.down": "scale down|smaller ui|make everything smaller|decrease scaling|"
    "display scale down|everything is too big",
    "cmd.toggle.fullscreen.desktop.on": "zen mode|fullscreen desktop on|distraction free mode on",
    "cmd.toggle.fullscreen.desktop.off": "zen mode off|leave zen mode|fullscreen desktop off|exit zen mode",
    "cmd.hyprland.workspace.layout.default.dwindle": "dwindle|default layout dwindle|dwindle by default",
    "cmd.hyprland.workspace.layout.default.scrolling": "scrolling layout|default layout scrolling|scrolling by default",
    "cmd.hyprland.workspace.layout.default.floating": "floating layout|default layout floating|float windows by default",
}



def _set(key, to):
    return wire.render(wire.setting(key, to))


def _both(key_a, key_b, to):
    return wire.render([wire.setting(key_a, to), wire.setting(key_b, to)])


def _cmd(*argv):
    return wire.render(wire.cmd(*argv))


def _menu(route):
    return _cmd("menu", "summon", route)


def _panel(name):
    return _cmd("shell", "shell", "toggle", "omarchy." + name)


NOTHING_FOR_IT = wire.render(wire.handoff("Makase has no command for that."))
GAPS = ("general.gaps_in", "general.gaps_out")
OPACITY = ("decoration.active_opacity", "decoration.inactive_opacity")

# Answer, then the ways people type it.
EXTRA = [
    (NOTHING_FOR_IT, "night light at 4000k|night light warmer|set night light temperature|make the night light stronger|"
     "keyboard backlight 50%|set keyboard brightness to 3|bar height 40|make the bar thicker|bar font size 14|make the dock bigger|"
     "make the dock icons smaller|animation speed faster|slower animations|sleep after 5 minutes|screen off after 2 minutes|"
     "rotate screen|rotate the display 90 degrees|resolution 1920x1080|set resolution to 2560x1440|refresh rate 144|144hz|"
     "cursor theme|bigger cursor|icon theme|wifi off|turn off wifi|airplane mode|vpn|hostname|mic volume 50"),
    (_set("input.sensitivity", "up"), "faster mouse|mouse faster|speed up the mouse|pointer faster|faster cursor|mouse too slow|"
     "increase mouse speed|raise pointer speed|more mouse sensitivity|faster pointer|increase the mouse tracking speed|bump mouse speed|"
     "speed up my cursor|cursor is too slow|mouse speed up|higher mouse sensitivity|make the mouse faster"),
    (_set("input.sensitivity", "down"), "slower mouse|mouse slower|slow down the mouse|pointer slower|mouse too fast|decrease mouse speed|"
     "lower pointer speed|less mouse sensitivity|slower cursor|reduce the mouse tracking speed|cursor is too fast|mouse speed down|"
     "lower mouse sensitivity|make the mouse slower"),
    (_set("input.sensitivity", "reset"), "reset mouse speed|default mouse speed|mouse speed back to default|reset pointer speed"),
    (_set("input.accel_profile", "flat"), "no mouse acceleration|mouse acceleration off|disable mouse acceleration|turn off mouse accel|flat mouse acceleration|"
     "raw mouse input|kill mouse acceleration"),
    (_set("input.accel_profile", "adaptive"), "mouse acceleration on|enable mouse acceleration|turn mouse accel back on"),
    (_set("input.left_handed", "on"), "left handed mouse|left-handed mode|swap mouse buttons|i'm left handed|lefty mouse"),
    (_both(*GAPS, "up"), "bigger gaps|more gaps|increase gaps|wider gaps|gaps bigger|make the gaps bigger|increase the gap size|larger gaps|more window spacing"),
    (_both(*GAPS, "down"), "smaller gaps|less gaps|decrease gaps|tighter gaps|thinner gaps|gaps smaller|make the gaps smaller|reduce the gaps|less window spacing"),
    (_set("general.border_size", "up"), "thicker borders|bigger borders|wider border|thicker window border|borders thicker|make borders thicker"),
    (_set("general.border_size", "down"), "thinner borders|smaller border|thinner window border|borders thinner|make borders thinner"),
    (_set("general.border_size", "0"), "no borders|remove window borders|border 0|borders off|no window border|hide window borders"),
    (_set("decoration.rounding", "up"), "rounder corners|more rounding|more rounded corners|increase corner radius"),
    (_set("decoration.rounding", "down"), "less rounding|less rounded corners|decrease corner radius"),
    (_set("decoration.shadow.enabled", "off"), "shadows off|no shadows|disable shadows|turn off window shadows|remove drop shadows|kill shadows"),
    (_set("decoration.shadow.enabled", "on"), "shadows on|enable shadows|drop shadows on|turn on window shadows|window shadows"),
    (_set("decoration.dim_inactive", "on"), "dim inactive windows|dim unfocused windows|dim background windows|darken inactive windows"),
    (_set("decoration.dim_inactive", "off"), "stop dimming inactive windows|don't dim inactive windows|no dimming|turn off window dimming"),
    (_set("input.touchpad.natural_scroll", "on"), "natural scrolling on|turn on natural scrolling|enable natural scroll|mac style scrolling|natural scrolling|"
     "natural scroll|enable natural scrolling|touchpad natural scrolling"),
    (_set("input.touchpad.natural_scroll", "off"), "natural scrolling off|disable natural scrolling|turn off natural scroll|no natural scrolling|normal scroll direction"),
    (_set("input.natural_scroll", "on"), "natural scrolling for the mouse|mouse natural scroll on|reverse mouse wheel scrolling|natural scroll on the mouse wheel"),
    (_set("input.natural_scroll", "off"), "mouse natural scroll off|no natural scrolling on the mouse|normal mouse wheel direction"),
    (_set("input.touchpad.tap_to_click", "on"), "tap to click|tap to click on|enable tap to click|tap-to-click on|turn on tap to click|tap clicking on"),
    (_set("input.touchpad.tap_to_click", "off"), "tap to click off|disable tap to click|no tap to click|turn off tap to click|tap-to-click off"),
    (_set("input.touchpad.disable_while_typing", "on"), "disable touchpad while typing|palm rejection on|ignore touchpad while typing"),
    (_set("input.touchpad.disable_while_typing", "off"), "touchpad while typing|keep the touchpad on while typing|palm rejection off"),
    (_set("input.repeat_rate", "up"), "faster key repeat|key repeat faster|keys repeat faster|speed up key repeat|increase key repeat rate|higher repeat rate"),
    (_set("input.repeat_rate", "down"), "slower key repeat|key repeat slower|decrease key repeat rate|lower repeat rate|slow down key repeat"),
    (_set("input.repeat_delay", "down"), "shorter repeat delay|shorter key repeat delay|keys should repeat sooner|decrease repeat delay"),
    (_set("input.repeat_delay", "up"), "longer repeat delay|longer key repeat delay|increase repeat delay"),
    (_set("input.numlock_by_default", "on"), "numlock on at startup|num lock on by default|enable numlock on boot|numlock always on"),
    (_set("keyboard.caps_lock", "escape"), "caps lock to escape|caps to esc|capslock as escape|make caps lock escape|caps lock = esc|remap caps lock to escape|"
     "caps as esc|use caps lock as escape|caps lock is escape|map caps to escape|capslock to esc"),
    (_set("keyboard.caps_lock", "ctrl"), "caps lock to ctrl|caps to control|capslock as ctrl|make caps lock control|caps lock as control|remap caps lock to ctrl|"
     "caps to ctrl|map caps lock to control|capslock to ctrl|caps lock = ctrl"),
    (_set("keyboard.caps_lock", "swap_escape"), "swap caps lock and escape|swap esc and caps|switch caps lock and escape|swap escape and caps lock"),
    (_set("keyboard.caps_lock", "swap_ctrl"), "swap caps lock and ctrl|swap ctrl and caps lock|switch caps lock and control"),
    (_set("keyboard.caps_lock", "off"), "disable caps lock|turn off caps lock|caps lock off|kill caps lock|no caps lock|caps lock does nothing"),
    (_set("keyboard.caps_lock", "backspace"), "caps lock to backspace|caps as backspace|make caps lock backspace|capslock = backspace"),
    (_set("keyboard.caps_lock", "super"), "caps lock to super|caps as super|caps lock as the windows key|make caps lock super"),
    (_set("keyboard.caps_lock", "default"), "reset caps lock|caps lock back to normal|normal caps lock|restore caps lock|caps lock default"),
    (_set("keyboard.swap_alt_super", "on"), "swap alt and super|swap super and alt|swap alt and win|switch alt and super|swap the alt and windows keys|swap win and alt"),
    (_set("keyboard.swap_alt_super", "off"), "unswap alt and super|stop swapping alt and super|alt and super back to normal"),
    (_set("keyboard.swap_ctrl_alt", "on"), "swap ctrl and alt|swap alt and ctrl|switch ctrl and alt|swap control and alt"),
    (_set("keyboard.swap_ctrl_alt", "off"), "unswap ctrl and alt|stop swapping ctrl and alt|ctrl and alt back to normal"),
    (_set("clock.hours", "12"), "12 hour clock|12h clock|12 hour time|am pm clock|use 12 hour time|clock in 12h format|12-hour clock|am/pm time"),
    (_set("clock.hours", "24"), "24 hour clock|24h clock|24 hour time|military time|use 24 hour time|clock in 24h format|24-hour clock"),
    (_set("clock.seconds", "on"), "show seconds|clock with seconds|seconds on the clock|show seconds in the clock|add seconds to the clock"),
    (_set("clock.seconds", "off"), "hide seconds|no seconds on the clock|clock without seconds|remove seconds from the clock"),
    (_set("clock.style", "date"), "show the date in the clock|date in the bar|clock with date|add the date to the clock|show date next to the time"),
    (_set("clock.style", "weekday"), "show the weekday in the clock|clock with day of week|day of the week in the bar|weekday in the clock"),
    (_set("clock.style", "time"), "clock time only|only show the time|just the time in the clock|no date in the clock"),
    (_set("audio.volume", "100%"), "max volume|volume to max|full volume|volume max|volume all the way up|maximum volume"),
    (_set("audio.volume", "50%"), "half volume|volume to half|volume halfway"),
    (_set("misc.vrr", "on"), "vrr on|enable vrr|turn on variable refresh rate|freesync on|enable adaptive sync|g-sync on"),
    (_set("misc.vrr", "off"), "vrr off|disable vrr|turn off variable refresh rate|freesync off"),
    (_set("cursor.zoom_factor", "up"), "zoom in|zoom the screen in|magnify the screen|zoom in more"),
    (_set("cursor.zoom_factor", "1"), "zoom out all the way|reset zoom|no zoom|zoom off|stop magnifying"),
    (_cmd("capture", "screenshot"), "screenshot|take a screenshot|take screenshot|grab a screenshot|capture the screen|screen shot|snap a screenshot"),
    (_cmd("capture", "screenshot", "region"), "screenshot region|screenshot a region|screenshot an area|region screenshot|screenshot selection|screenshot part of the screen"),
    (_cmd("capture", "screenshot", "windows"), "screenshot window|screenshot this window|window screenshot|screenshot a window"),
    (_cmd("capture", "screenshot", "fullscreen"), "fullscreen screenshot|screenshot the whole screen|screenshot full screen|full screenshot|screenshot everything"),
    (_menu("trigger.capture.screenrecord"), "record screen|record the screen|screen recording|start screen recording|record my screen|screen record|screencast"),
    (_menu("trigger.capture.screenrecord.stop"), "stop recording|stop screen recording|stop the recording|end screen recording"),
    (_menu("system.suspend"), "suspend|sleep|go to sleep|suspend the computer|sleep now|put the computer to sleep|suspend now|put the laptop to sleep"),
    (_menu("system.hibernate"), "hibernate|hibernate now|hibernate the computer|hibernate the laptop"),
    (_menu("update.omarchy"), "update|update system|system update|update omarchy|update everything|upgrade|run updates|upgrade the system|install updates|"
     "check for updates|update the system|update my system|upgrade packages|update all packages"),
    (_menu("trigger.capture.color"), "color picker|pick a color|pick color|eyedropper|grab a color from the screen|colour picker"),
    (_menu("trigger.capture.text"), "ocr|copy text from the screen|grab text from screen|extract text from the screen|screen ocr"),
    (_menu("learn.keybindings"), "keybindings|show keybindings|show shortcuts|keyboard shortcuts|list keybindings|what are the shortcuts|hotkeys|show hotkeys|"
     "cheat sheet|list shortcuts|what are the keybindings"),
    (_menu("learn.omarchy"), "manual|omarchy manual|open the manual|docs|omarchy docs|read the manual"),
    (_cmd("launch", "about"), "about|about this computer|system info|what version of omarchy|omarchy version|show system info|about omarchy|which omarchy version"),
    (_panel("clipboard"), "clipboard|clipboard history|show clipboard|open clipboard history|open the clipboard|clipboard manager"),
    (_panel("emojis"), "emoji|emojis|emoji picker|open emoji picker|pick an emoji|insert an emoji|open emojis"),
    (_panel("network"), "wifi|wi-fi|connect to wifi|wifi settings|open wifi|networks|pick a wifi network|join wifi|open network settings|connect to a wifi network|"
     "show wifi networks|network settings"),
    (_panel("bluetooth"), "bluetooth settings|pair bluetooth device|connect bluetooth headphones|bluetooth devices|open bluetooth|pair a bluetooth device|"
     "pair my headphones|connect a bluetooth speaker"),
    (_panel("audio"), "audio settings|sound settings|open audio|audio devices|open sound settings|audio panel|sound devices"),
    (_panel("clock"), "calendar|show calendar|open the calendar|show the calendar"),
    (_panel("power"), "battery|battery status|show battery|power settings|battery panel|power panel"),
    (_panel("monitor"), "monitor panel|open the monitor panel|display panel"),
    (_cmd("powerprofiles", "set", "autodetect", "performance"), "performance mode|power profile performance|high performance|max performance|performance profile"),
    (_cmd("powerprofiles", "set", "autodetect", "power-saver"), "power saver|battery saver|power saving mode|low power mode|save battery|power saver mode"),
    (_cmd("powerprofiles", "set", "autodetect", "balanced"), "balanced mode|balanced power|power profile balanced|balanced profile"),
    (_cmd("hyprland", "monitor", "internal", "mirror", "on"), "mirror display|mirror screen|mirror my screen|duplicate display|mirror to projector|mirror displays"),
    (_cmd("hyprland", "monitor", "internal", "mirror", "off"), "stop mirroring|mirror off|unmirror display|stop mirroring my screen"),
    (_cmd("hyprland", "monitor", "internal", "off"), "laptop screen off|turn off laptop screen|disable laptop display|internal display off|turn off the built-in screen"),
    (_cmd("hyprland", "monitor", "internal", "on"), "laptop screen on|turn laptop screen back on|internal display on|enable laptop display"),
    (_cmd("audio", "output", "switch"), "switch audio output|next audio output|change audio output|switch speakers|change output device|switch sound output"),
    (_cmd("hyprland", "window", "close", "all"), "close all windows|close everything|close every window|kill all windows|close all"),
    (_cmd("hyprland", "workspace", "layout", "toggle"), "next layout|cycle layout|switch layout|toggle layout|change this workspace's layout"),
    (_menu("update.timezone"), "timezone|change timezone|set timezone|change the time zone|fix timezone|update timezone"),
    (_menu("update.time"), "sync clock|fix the clock|sync time|time is wrong|clock is wrong|sync the time"),
    (_menu("update.password.user"), "change password|change my password|new password|change login password|update my password"),
    (_menu("setup.security.fingerprint"), "fingerprint|set up fingerprint|add fingerprint|fingerprint login|enroll fingerprint|setup fingerprint reader"),
    (_menu("setup.monitors"), "monitor settings|monitor config|edit monitors|open monitor config|display settings|configure monitors"),
    (_menu("setup.keybindings"), "edit keybindings|open keybindings file|edit my shortcuts file|keybindings config"),
    (_menu("setup.config.hyprland"), "edit hyprland config|open hyprland config|hyprland config|edit my hyprland config"),
    (_cmd("dns", "Cloudflare"), "dns cloudflare|use cloudflare dns|dns 1.1.1.1|set dns to 1.1.1.1|cloudflare dns|change the dns server to 1.1.1.1"),
    (_cmd("dns", "Google"), "dns google|use google dns|dns 8.8.8.8|set dns to 8.8.8.8|google dns"),
    (_cmd("dns", "DHCP"), "dns auto|automatic dns|default dns|dns dhcp|reset dns|dns from the router"),
    (_menu("trigger.tests.network-speedtest"), "speed test|internet speed test|test my internet speed|speedtest|run a speed test|how fast is my internet"),
    (_menu("install.package"), "install a package|install something|install software|package install|add a package"),
    (_menu("remove.package"), "remove a package|uninstall something|uninstall software|uninstall a package"),
    (_menu("install.webapp"), "install a web app|new web app|add a webapp|make a web app"),
    (_menu("appearance.theme"), "themes|theme picker|show themes|browse themes|theme menu|list themes|show me the themes"),
    (_menu("appearance.background"), "wallpapers|backgrounds|show wallpapers|browse wallpapers|wallpaper picker|pick a wallpaper|choose a wallpaper"),
    (_menu("appearance.font"), "fonts|font picker|show fonts|browse fonts|list fonts"),
    (_cmd("toggle", "screensaver"), "disable the screensaver|turn off the screensaver for good|no screensaver|never show the screensaver|enable the screensaver again"),
    (_cmd("bar", "reset"), "reset the bar|default bar|bar back to default|restore the default bar"),
    (wire.render(wire.handoff("Makase does not run commands or touch files.")),
     "git pull|git push|git log|git diff|git commit -m wip|git checkout main|git stash|git clone https://github.com/acme/tool|ls|ls -la|ll|pwd|cd ~|"
     "cd projects|top|df -h|du -sh *|docker ps|docker compose up|npm install|npm run dev|pnpm install|yarn build|make|make build|cargo build|"
     "cargo test|python main.py|python3 script.py|node index.js|ssh myserver|cat notes.txt|sudo pacman -Syu|pacman -S htop|yay -S spotify|"
     "systemctl status sshd|journalctl -f|ps aux|kill -9 1234|chmod +x run.sh|mkdir test|touch file.txt|rm old.txt|mv a.txt b.txt|cp a b|"
     "grep -r todo .|curl example.com|wget https://example.com/file.zip|tar -xzf archive.tar.gz|whoami|uname -a|free -h|ip a|ping 1.1.1.1|"
     "nvim ~/.bashrc|vim notes.md|echo hello|history|clear|exit|sudo reboot|tmux attach|htop -u me|brew install wget|apt update"),
]

def _ask(question):
    return wire.render(wire.ask(question))


# A bare word names a setting and gives no value, so the right reply is a question.
EXTRA += [
    (_ask("Sharp, rounded or theme?"), "window corners|corner style|the corners|corners?|change corners"),
    (_ask("Opaque, transparent or glassy?"), "transparency|opacity|window opacity|windows transparency|transparency setting"),
    (_ask("Which side: top, bottom, left or right?"), "bar position|bar somewhere else|bar placement|reposition the bar|the bar needs to move|move bar|"
     "dock position|dock placement|reposition the dock|move dock|the dock should move"),
    (_ask("Dwindle, scrolling or floating?"), "layout|default layout|window layout|tiling layout|different layout|change layout|switch layouts|new layout"),
    (_ask("Which keyboard layout?"), "keyboard layout|keyboard language|another keyboard layout|different keyboard layout|kb layout|change kb layout"),
    (_ask("Which theme?"), "theme|new theme|another theme|different theme|theme change"),
    (_ask("Which font?"), "font|new font|another font|font change|change font"),
    (_ask("What brightness, from 1% to 100%?"), "brightness|brightness level|display brightness|set the brightness level|brightness?"),
    (_ask("Up, down or mute?"), "sound level|audio volume|volume setting|the volume|set volume"),
    (_ask("What size, from 9 to 20?"), "text size|font size|change text size|set font size|size of the text"),
    (_ask("In how many minutes?"), "reminder|remind me|set a reminder|new reminder|add a reminder|i need a reminder|make a reminder"),
    (_ask("Which browser?"), "browser|change browser|default browser?|another browser"),
    (_ask("Which terminal?"), "terminal|default terminal|change terminal|another terminal"),
    (_ask("Which editor?"), "editor|default editor|change editor|another editor"),
    (_ask("Which keys?"), "keybinding|new shortcut|add a keybinding|make a shortcut|new hotkey|add a shortcut|create a keybind|new keybinding"),
    (_ask("Which color?"), "border color|window border color|change border colour|new border color"),
    (_ask("Escape, Ctrl, Super or Backspace?"), "caps lock|caps lock key|change caps lock|caps lock remap"),
    (_ask("Faster or slower?"), "mouse speed|pointer speed|mouse sensitivity|cursor speed|tracking speed"),
    (_ask("12-hour, 24-hour, with seconds or with the date?"), "clock|clock format|bar clock|time format"),
    (_ask("Which image?"), "wallpaper from file|custom wallpaper|my own wallpaper|background from a file|pick my own background image"),
    (_ask("After how long?"), "auto lock|lock timeout|screensaver timeout|idle time|idle timeout|auto lock time"),
    (_ask("Which app?"), "autostart|startup apps|add a startup app|autostart something"),
    (NOTHING_FOR_IT, "set refresh rate to 60hz|change the refresh rate|monitor refresh rate 165|120 hz|refresh rate 240hz|set the monitor to 144hz|"
     "refresh rate to 75|switch to 60 hz|higher refresh rate"),
]

# Other names people use for a font.
FONT_ALIASES = {"CaskaydiaMono Nerd Font": ["cascadia", "cascadia mono", "caskaydia", "caskaydia mono"], "JetBrainsMono Nerd Font": ["jetbrains", "jetbrains mono"],
                "MesloLGS Nerd Font": ["meslo", "meslo lgs"], "BlexMono Nerd Font": ["blex", "blex mono"], "iA Writer Mono S": ["ia writer", "ia writer mono"],
                "FiraCode Nerd Font": ["fira code", "firacode"], "Hack Nerd Font": ["hack"], "Iosevka Nerd Font": ["iosevka"], "ZedMono Nerd Font": ["zed mono"],
                "0xProto Nerd Font": ["0xproto"], "Lilex Nerd Font": ["lilex"], "Liberation Mono": ["liberation"], "Nimbus Mono PS": ["nimbus mono", "nimbus"],
                "Adwaita Mono": ["adwaita"], "DejaVu Sans Mono": ["dejavu", "dejavu mono"], "IBM Plex Mono": ["plex mono", "ibm plex"]}
FONT_FRAMES = ["{f}", "{f} font", "use {f}", "font {f}", "set font to {f}", "switch to {f}", "change font to {f}", "use the {f} font", "{f} please", "font: {f}",
               "make the font {f}", "i want the {f} font", "switch the font to {f}", "{f} as the font", "set {f} as my font", "go with {f}"]

LANGUAGES = {"de": "german", "fr": "french", "es": "spanish", "it": "italian", "pt": "portuguese", "ru": "russian", "jp": "japanese",
             "kr": "korean", "se": "swedish", "no": "norwegian", "dk": "danish", "fi": "finnish", "pl": "polish", "tr": "turkish",
             "gr": "greek", "ua": "ukrainian", "nl": "dutch", "cz": "czech", "hu": "hungarian", "il": "hebrew", "ara": "arabic",
             "us": "us", "gb": "uk", "dvorak": "dvorak", "colemak": "colemak", "br": "brazilian", "ch": "swiss", "ro": "romanian"}

# How people write a key combo.
MOD_STYLES = [
    ({"CTRL": "ctrl", "ALT": "alt", "SUPER": "super", "SHIFT": "shift"}, "-", str.lower, 22),
    ({"CTRL": "ctrl", "ALT": "alt", "SUPER": "super", "SHIFT": "shift"}, "+", str.lower, 22),
    ({"CTRL": "Ctrl", "ALT": "Alt", "SUPER": "Super", "SHIFT": "Shift"}, "+", str.upper, 14),
    ({"CTRL": "Ctrl", "ALT": "Alt", "SUPER": "Super", "SHIFT": "Shift"}, " + ", str.upper, 8),
    ({"CTRL": "ctrl", "ALT": "alt", "SUPER": "super", "SHIFT": "shift"}, " ", str.lower, 10),
    ({"CTRL": "control", "ALT": "alt", "SUPER": "win", "SHIFT": "shift"}, "-", str.lower, 5),
    ({"CTRL": "Ctrl", "ALT": "Alt", "SUPER": "Win", "SHIFT": "Shift"}, "-", str.upper, 6),
    ({"CTRL": "CTRL", "ALT": "ALT", "SUPER": "SUPER", "SHIFT": "SHIFT"}, "+", str.upper, 4),
    ({"CTRL": "control", "ALT": "alt", "SUPER": "meta", "SHIFT": "shift"}, "+", str.lower, 3),
    ({"CTRL": "ctrl", "ALT": "alt", "SUPER": "mod", "SHIFT": "shift"}, "+", str.lower, 2),
]
KEY_SAID = {"RETURN": "enter", "SPACE": "space", "TAB": "tab", "ESCAPE": "esc", "BACKSPACE": "backspace", "DELETE": "delete", "HOME": "home",
            "END": "end", "COMMA": "comma", "PERIOD": "period", "SLASH": "slash", "SEMICOLON": "semicolon", "MINUS": "minus", "EQUAL": "equals",
            "LEFT": "left", "RIGHT": "right", "UP": "up", "DOWN": "down", "PAGEUP": "pageup", "PAGEDOWN": "pagedown", "INSERT": "insert",
            "MENU": "menu", "PRINT": "print"}


def typed_keys(rng, mods, key):
    """One way a person writes `mods` + `key`."""
    words, joiner, case, _ = rng.choices(MOD_STYLES, [s[3] for s in MOD_STYLES])[0]
    name = KEY_SAID.get(key, key)
    return joiner.join([words[m] for m in mods] + [case(name) if len(name) == 1 else (name.capitalize() if case is str.upper else name)])


# What a remapped key should do: the keys sent, then (noun phrases, verb phrases).
EDITS = [
    ("HOME", "beginning of line|start of line|the beginning of the line|line start|the start of the line|home",
     "go to beginning of line|jump to the start of the line|move to line start|go to the beginning of the line|move the cursor to the start of the line|act as home"),
    ("END", "end of line|the end of the line|line end|end",
     "go to end of line|jump to the end of the line|move to line end|go to the end of the line|move the cursor to the end of the line|act as end"),
    ("CTRL + LEFT", "back one word|previous word|word left|one word back", "go back a word|move back one word|jump to the previous word|move one word left"),
    ("CTRL + RIGHT", "forward one word|next word|word right|one word forward", "go forward a word|move forward one word|jump to the next word|move one word right"),
    ("CTRL + BACKSPACE", "delete previous word|delete word backwards|delete the word before the cursor", "delete the previous word|delete the last word|delete a word backwards|kill the word before the cursor"),
    ("CTRL + DELETE", "delete next word|delete word forward", "delete the next word|delete the word after the cursor"),
    ("PAGEUP", "page up|pgup", "page up|scroll up a page|act as page up"),
    ("PAGEDOWN", "page down|pgdn", "page down|scroll down a page|act as page down"),
    ("CTRL + HOME", "top of the document|start of the file|the top of the page", "go to the top of the document|jump to the start of the file"),
    ("CTRL + END", "bottom of the document|end of the file|the bottom of the page", "go to the bottom of the document|jump to the end of the file"),
    ("CTRL + C", "copy", "copy"), ("CTRL + V", "paste", "paste"), ("CTRL + X", "cut", "cut"), ("CTRL + Z", "undo", "undo"),
    ("CTRL + SHIFT + Z", "redo", "redo"), ("CTRL + A", "select all", "select all|select everything"), ("CTRL + S", "save", "save"),
    ("CTRL + F", "find|search", "find|open find"), ("CTRL + T", "new tab", "open a new tab"), ("CTRL + W", "close tab", "close the tab|close the current tab"),
    ("CTRL + SHIFT + T", "reopen closed tab", "reopen the closed tab|reopen the last tab"), ("CTRL + TAB", "next tab", "go to the next tab|switch to the next tab"),
    ("CTRL + SHIFT + TAB", "previous tab", "go to the previous tab|switch to the previous tab"), ("F5", "reload|refresh", "reload the page|refresh"),
    ("DELETE", "delete|forward delete|del", "delete the next character|delete forward|act as delete"),
    ("BACKSPACE", "backspace", "delete the previous character|act as backspace|backspace"),
    ("LEFT", "left|left arrow|the left arrow", "move left|move the cursor left|go back one character|act as the left arrow"),
    ("RIGHT", "right|right arrow|the right arrow", "move right|move the cursor right|go forward one character|act as the right arrow"),
    ("UP", "up|up arrow|the up arrow", "move up|go up a line|go to the previous line|act as the up arrow"),
    ("DOWN", "down|down arrow|the down arrow", "move down|go down a line|go to the next line|act as the down arrow"),
    ("ESCAPE", "escape|esc", "act as escape|send escape|be escape"), ("RETURN", "enter|return", "act as enter|send enter|be enter"),
    ("TAB", "tab", "act as tab|send tab"),
]
# {k} is the key combo, {n} a noun phrase, {v} a verb phrase.
REMAP_FRAMES = [
    ("let {k} go to {n}", 6), ("make {k} {v}", 12), ("{k} should {v}", 10), ("{k} to {n}", 8), ("map {k} to {n}", 9), ("remap {k} to {n}", 9),
    ("{k} = {n}", 3), ("bind {k} to {n}", 6), ("i want {k} to {v}", 6), ("have {k} {v}", 4), ("let {k} {v}", 8), ("{k} {n}", 4),
    ("set {k} to {n}", 4), ("use {k} to {v}", 5), ("{k} -> {n}", 2), ("can you make {k} {v}", 3), ("please make {k} {v}", 3),
    ("{k} for {n}", 3), ("make {k} work as {n}", 3), ("i'd like {k} to {v}", 2), ("{k} needs to {v}", 2), ("change {k} to {v}", 3),
]
# The second and third remap in one request say less.
REMAP_TAILS = [("{k} go to {n}", 5), ("{k} to {n}", 8), ("{k} {v}", 6), ("{k} should {v}", 4), ("make {k} {v}", 4), ("{k} for {n}", 2), ("let {k} {v}", 3), ("{k} = {n}", 2), ("{k} {n}", 3)]

# What a window key can do, as a verb phrase.
DOES = {
    "close-window": "close the window|close window|close the active window|kill the window|close the current window",
    "close-all-windows": "close all windows|close every window",
    "fullscreen": "fullscreen|toggle fullscreen|make the window fullscreen|go full screen|fullscreen the window",
    "maximize": "maximize|maximize the window|toggle maximize",
    "toggle-floating": "toggle floating|float the window|make the window float|toggle float",
    "toggle-split": "toggle split|flip the split|change the split direction",
    "minimize": "minimize|minimize the window|hide the window",
    "focus-left": "focus left|focus the window on the left|move focus left", "focus-right": "focus right|focus the window on the right|move focus right",
    "focus-up": "focus up|focus the window above|move focus up", "focus-down": "focus down|focus the window below|move focus down",
    "swap-left": "move the window left|swap window left|move window left", "swap-right": "move the window right|swap window right|move window right",
    "swap-up": "move the window up|swap window up", "swap-down": "move the window down|swap window down",
    "wider": "make the window wider|widen the window|grow the window width", "narrower": "make the window narrower|shrink the window width",
    "taller": "make the window taller|grow the window height", "shorter": "make the window shorter|shrink the window height",
    "next-window": "next window|cycle windows|focus the next window|switch to the next window", "previous-window": "previous window|focus the previous window",
    "next-workspace": "next workspace|go to the next workspace|switch to the next workspace",
    "previous-workspace": "previous workspace|go to the previous workspace|switch to the previous workspace",
    "last-workspace": "last workspace|go back to the last workspace|previous used workspace",
    "next-monitor": "focus the next monitor|next monitor|switch to the other monitor",
    "window-to-left-monitor": "move the window to the left monitor|send window to the left monitor",
    "window-to-right-monitor": "move the window to the right monitor|send window to the right monitor",
    "scratchpad": "toggle the scratchpad|show the scratchpad|scratchpad", "window-to-scratchpad": "send the window to the scratchpad|move window to scratchpad",
    "toggle-group": "toggle group|group windows|toggle window grouping", "cycle-layout": "cycle layout|next layout|switch layout",
    "color-picker": "open the color picker|pick a color|color picker", "show-keybindings": "show keybindings|show the shortcuts list",
    "play-pause": "play pause|play/pause|pause the music|toggle play", "next-track": "next track|next song|skip song", "previous-track": "previous track|previous song|last song",
}
# Commands worth a key, as a verb phrase.
RUNS = [
    (["toggle", "nightlight"], "toggle night light|toggle the night light|night light"),
    (["system", "lock"], "lock the screen|lock|lock screen"),
    (["capture", "screenshot"], "take a screenshot|screenshot"),
    (["capture", "screenshot", "region"], "screenshot a region|take a region screenshot"),
    (["audio", "output", "volume", "mute-toggle"], "mute|toggle mute|mute the sound"),
    (["audio", "input", "mute"], "mute the mic|toggle the microphone|mute my microphone"),
    (["theme", "bg", "next"], "next wallpaper|change the wallpaper|next background"),
    (["toggle", "bar"], "toggle the bar|hide the bar|show or hide the bar"),
    (["launch", "screensaver"], "start the screensaver|screensaver"),
    (["toggle", "notification", "silencing"], "toggle do not disturb|do not disturb|toggle dnd"),
    (["menu", "summon", "system.suspend"], "suspend|sleep|suspend the computer"),
    (["toggle", "idle"], "toggle stay awake|toggle caffeine mode"),
    (["toggle", "touchpad"], "toggle the touchpad|toggle touchpad"),
    (["bluetooth", "power", "toggle"], "toggle bluetooth"),
    (["hyprland", "window", "gaps", "toggle"], "toggle gaps|toggle window gaps"),
    (["toggle", "fullscreen", "desktop"], "toggle zen mode|toggle fullscreen desktop"),
    (["menu", "summon", "trigger.capture.screenrecord"], "record the screen|start a screen recording"),
    (["audio", "output", "switch"], "switch audio output|switch the audio output"),
    (["brightness", "display", "+10%"], "raise brightness|brightness up"), (["brightness", "display", "10%-"], "lower brightness|brightness down"),
    (["audio", "output", "volume", "raise"], "volume up|raise the volume"), (["audio", "output", "volume", "lower"], "volume down|lower the volume"),
]
BIND_FRAMES = ["bind {k} to {v}", "{k} to {v}", "make {k} {v}", "{k} should {v}", "use {k} to {v}", "map {k} to {v}", "set {k} to {v}", "i want {k} to {v}",
               "{k} = {v}", "{k} {v}", "keybind {k} {v}", "shortcut {k} to {v}", "add a shortcut {k} to {v}", "bind {v} to {k}", "{v} with {k}", "{v} on {k}"]
UNBIND_FRAMES = ["unbind {k}", "remove the {k} shortcut", "disable {k}", "delete the {k} keybinding", "remove {k} binding", "turn off the {k} shortcut",
                 "{k} should do nothing", "clear {k}", "kill the {k} hotkey", "unbind {k} please", "remove keybinding {k}", "get rid of the {k} shortcut",
                 "disable the {k} keybind", "make {k} do nothing", "unmap {k}", "drop the {k} binding"]
BG_FRAMES = ["change the desktop background to {x}", "set wallpaper to {x}", "wallpaper {x}", "use {x} as my wallpaper", "background {x}",
             "set the background to {x}", "make {x} my wallpaper", "switch wallpaper to {x}", "{x} as background", "set bg {x}",
             "change wallpaper to {x} please", "set {x} as the desktop background", "change the background to {x}", "wallpaper to {x}",
             "i want {x} as my wallpaper", "use the {x} wallpaper", "set desktop picture to {x}", "can you set the wallpaper to {x}",
             "change my wallpaper to {x}", "background to {x}", "put {x} as my background", "set my desktop background to {x}", "{x} wallpaper"]
BG_WORDS = """aurora canyon harbor meadow glacier lagoon cedar dunes tundra orchid ember cobalt marble willow prairie summit reef
comet lantern fjord monsoon citrus velvet thunder island cathedral lighthouse skyline horizon galaxy blossom rainforest savanna
volcano coral twilight dawn dusk moonrise nightfall autumn winter spring neon pixel retro abstract gradient kyoto paris lisbon oslo
berlin cairo sahara everest yosemite iceland patagonia fuji saturn jupiter orion andromeda foggy stormy golden crimson emerald""".split()
START_FRAMES = ["start {x} at login", "autostart {x}", "launch {x} on startup", "open {x} when i log in", "{x} on startup", "run {x} at boot",
                "add {x} to autostart", "start {x} automatically", "always start {x} on login", "auto start {x}", "make {x} start at login",
                "start {x} when the computer boots", "launch {x} automatically at login", "{x} at login", "open {x} on boot"]
PIN_FRAMES = ["pin {x} to the dock", "add {x} to the dock", "dock pin {x}", "put {x} in the dock", "keep {x} in the dock", "pin {x}", "{x} in the dock please"]
UNPIN_FRAMES = ["unpin {x} from the dock", "remove {x} from the dock", "take {x} off the dock", "dock unpin {x}", "unpin {x}", "get {x} out of the dock"]


def _pick(rng, frames):
    return rng.choices([f for f, _ in frames], [w for _, w in frames])[0]


def some_keys(rng, sets=None):
    """A key combo as (normal form, typed form)."""
    mods = spec.weighted(rng, sets or spec.MOD_SETS)
    key, _ = rng.choice(spec.KEYS)
    return " + ".join(mods + [key]), typed_keys(rng, mods, key)


def remap_source(rng):
    mods = spec.weighted(rng, more.REMAP_MODS)
    if mods:
        key = rng.choice(list("ABCDEFGHIJKLMNOPQRSTUVWXYZ") * 3 + [k for k, _ in spec.NAMED_KEYS])
    else:
        key = rng.choice([k for k, _ in more.BARE_KEYS])
    return " + ".join(mods + [key]), typed_keys(rng, mods, key)


def remap_part(rng, frames, taken):
    """One remap as (answer, text), on a key no earlier part took."""
    while True:
        keys, typed = remap_source(rng)
        chord, nouns, verbs = rng.choice(EDITS)
        if keys not in taken and keys != chord:
            taken.add(keys)
            text = _pick(rng, frames).format(k=typed, n=rng.choice(nouns.split("|")), v=rng.choice(verbs.split("|")))
            return wire.remap(keys, chord), text


def made_file(rng):
    """A background the way people point at one: a file, a path or a name."""
    word = rng.choice(BG_WORDS)
    second = rng.choice(BG_WORDS)
    ext = rng.choice(["jpg", "jpg", "png", "png", "jpeg", "webp", "JPG", "gif", "mp4"])
    stem = rng.choice([word, word, f"{word}-{second}", f"{word}_{second}", f"{word}{rng.randint(1, 99)}", f"IMG_{rng.randint(1000, 9999)}",
                       f"DSC{rng.randint(10000, 99999)}", f"wallhaven-{rng.randint(100000, 999999)}", f"{word.capitalize()}{second.capitalize()}"])
    roll = rng.random()
    if roll < 0.28:
        return f"{stem}.{ext}"
    if roll < 0.52:
        folder = rng.choice(["~/Pictures", "~/Pictures/Wallpapers", "~/Downloads", "~/wallpapers", "~/Pictures/walls", "~", "~/Desktop",
                             f"/home/{rng.choice(['sam', 'alex', 'kim', 'jo', 'max', 'user'])}/Pictures", "/usr/share/backgrounds", "~/Documents/art"])
        return f"{folder}/{stem}.{ext}"
    if roll < 0.72:
        return rng.choice([word, word.capitalize(), word.upper()])
    if roll < 0.94:
        return rng.choice([f"{word} {second}", f"{word.capitalize()} {second.capitalize()}", f"the {word}"])
    return f"{word.capitalize()} {second.capitalize()} {rng.choice(BG_WORDS).capitalize()}"


def made_repo(rng):
    user = rng.choice(["bjarneo", "tahayvr", "catlee", "hoblin", "ryrobes", "dotsilva", "nyx", "vale", "omacom", "mira", "tkw", "jun-h", "pixelsmith", "r3d", "oak"])
    word = rng.choice(BG_WORDS)
    host = rng.choice(["github.com"] * 8 + ["gitlab.com", "codeberg.org"])
    return f"https://{host}/{user}/{rng.choice(['omarchy-', 'omarchy-', ''])}{word}{rng.choice(['-theme', '-theme', '-omarchy', ''])}{rng.choice(['', '', '.git'])}"


def patterned(rng):
    """Yields (label, request, answer) for requests written from patterns."""
    leaves = set()
    for route, label, _ in spec.POLICY["routes"]:
        parts = label.split(" > ")
        if parts[0] in ("Install", "Remove") and len(parts) >= 3 and parts[-1].isascii() and route not in more.ROUTE_DESC:
            leaf = parts[-1].split(" (")[0]
            leaves.add(leaf.lower())
            verbs = ["install {x}", "get {x}", "{x} install", "add {x}", "i need {x}", "install {x} please", "can you install {x}"] if parts[0] == "Install" else \
                    ["uninstall {x}", "remove {x}", "delete {x}", "get rid of {x}", "{x} uninstall", "uninstall {x} please"]
            for frame in rng.sample(verbs, 4):
                yield "menu", frame.format(x=rng.choice([leaf, leaf.lower(), leaf.lower()])), _menu(route)
    unknown = [n for n in spec.MORE_APPS + spec.MORE_TUIS if n.lower() not in leaves]
    for name in rng.sample(unknown, 150):
        name = rng.choice([name, name.lower()])
        frame = rng.choice(["install {x}", "install {x}", "get {x}", "add the {x} package", "i need {x} installed", "install {x} please", "can you install {x}"])
        yield "menu", frame.format(x=name), _menu("install.package")
    # Some apps have an install entry and no remove entry. Removing one goes through the package picker.
    routes = {route for route, _, _ in spec.POLICY["routes"]}
    one_way = [label.split(" > ")[-1] for route, label, _ in spec.POLICY["routes"]
               if route.startswith("install.") and route not in more.ROUTE_DESC and label.isascii() and "remove." + route[len("install."):] not in routes
               and not route.startswith(("install.service.", "install.style.")) or route in ("install.service.spotify", "install.service.signal", "install.service.slack",
                                                                                              "install.service.notion", "install.service.bitwarden", "install.service.nordvpn")]
    for name in rng.sample(unknown, 160) + one_way * 4:
        frame = rng.choice(["uninstall {x}", "uninstall {x}", "remove {x}", "remove the {x} package", "uninstall {x} please", "get rid of the {x} package", "delete {x}", "{x} uninstall"])
        yield "menu", frame.format(x=rng.choice([name, name.lower()])), _menu("remove.package")
    # A font by its name, its short name or a nickname. build.py gives each row lists with and without it.
    for font in spec.FONTS:
        names = {font, font.lower(), font.replace(" Nerd Font", ""), font.replace(" Nerd Font", "").lower(), *FONT_ALIASES.get(font, [])}
        for name in sorted(names):
            for frame in rng.sample(FONT_FRAMES, 4):
                yield "font", frame.format(f=name), _cmd("font", "set", font)
    # A reminder with no time.
    for task in spec.TASKS:
        for frame in rng.sample(["remind me to {t}", "reminder to {t}", "set a reminder to {t}", "remind me about {t}", "don't let me forget to {t}", "remind me {t}",
                                 "i need a reminder to {t}", "reminder: {t}", "remind me to {t} later", "can you remind me to {t}"], 4):
            yield "ask", frame.format(t=task), _ask("In how many minutes?")
    # A key to remap with nothing said about what it should do.
    for _ in range(220):
        _, typed = remap_source(rng)
        frame = rng.choice(["remap {k}", "remap {k}", "rebind {k}", "change what {k} does", "remap the {k} key", "{k} should do something else", "remap {k} please",
                            "i want to remap {k}", "change the {k} key", "make {k} do something different", "can you remap {k}", "remap {k} to something else"])
        yield "ask", frame.format(k=typed), wire.render(wire.ask("What should it do?"))

    def numbers(label, frames, values, answer):
        for value in values:
            for frame in frames.split("|"):
                yield label, frame.format(n=value), answer(value)

    yield from numbers("set", "increase the mouse speed by {n}%|mouse {n}% faster|pointer speed up {n} percent|raise mouse sensitivity by {n}%|"
                       "increase mouse tracking speed by {n} percent|speed up the cursor by {n}%|mouse speed +{n}%",
                       (10, 15, 20, 25, 30, 40, 50, 60, 75, 100), lambda n: _set("input.sensitivity", f"up {n}%"))
    yield from numbers("set", "decrease the mouse speed by {n}%|mouse {n}% slower|pointer speed down {n} percent|lower mouse sensitivity by {n}%|"
                       "reduce mouse tracking speed by {n} percent|slow the cursor down by {n}%|mouse speed -{n}%",
                       (10, 15, 20, 25, 30, 40, 50, 60, 75), lambda n: _set("input.sensitivity", f"down {n}%"))
    yield from numbers("set", "volume {n}|volume {n}%|set volume to {n}|vol {n}|volume at {n} percent|sound to {n}%|{n}% volume|set the volume to {n}%",
                       (0, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100), lambda n: _set("audio.volume", f"{n}%"))
    yield from numbers("set", "volume up {n}%|turn it up by {n}%|raise the volume by {n}|volume +{n}|increase volume by {n} percent|{n}% louder",
                       (5, 10, 15, 20, 25, 30, 40, 50), lambda n: _set("audio.volume", f"up {n}%"))
    yield from numbers("set", "volume down {n}%|turn it down by {n}%|lower the volume by {n}|volume -{n}|decrease volume by {n} percent|{n}% quieter",
                       (5, 10, 15, 20, 25, 30, 40, 50), lambda n: _set("audio.volume", f"down {n}%"))
    yield from numbers("set", "gaps {n}|set gaps to {n}|gap size {n}|{n}px gaps|window gaps {n}|gaps to {n} pixels|set window gap to {n}|gaps of {n} pixels",
                       (0, 1, 2, 3, 4, 5, 6, 8, 10, 12, 14, 15, 16, 20, 24, 30), lambda n: _both(*GAPS, n))
    yield from numbers("set", "inner gaps {n}|gaps in {n}|set inner gaps to {n}|{n}px inner gaps|gaps between windows {n}",
                       (0, 2, 3, 4, 5, 6, 8, 10, 12, 16, 20), lambda n: _set("general.gaps_in", n))
    yield from numbers("set", "outer gaps {n}|gaps out {n}|set outer gaps to {n}|{n}px outer gaps|screen edge gaps {n}",
                       (0, 4, 5, 8, 10, 12, 15, 20, 30, 40), lambda n: _set("general.gaps_out", n))
    yield from numbers("set", "opacity {n}%|window opacity {n}%|set opacity to {n}%|windows {n}% opaque|window opacity to {n} percent|{n}% opacity",
                       (50, 60, 70, 75, 80, 85, 90, 95, 100), lambda n: _both(*OPACITY, f"{n}%"))
    yield from numbers("set", "inactive windows {n}% opacity|unfocused window opacity {n}%|inactive opacity {n}%|inactive window opacity to {n}%",
                       (40, 50, 60, 70, 75, 80, 85, 90, 100), lambda n: _set("decoration.inactive_opacity", f"{n}%"))
    yield from numbers("set", "active window opacity {n}%|focused window opacity {n}%|active opacity {n}%|opacity of the focused window to {n}%",
                       (70, 80, 85, 90, 95, 100), lambda n: _set("decoration.active_opacity", f"{n}%"))
    yield from numbers("set", "opacity {n}|set window opacity to {n}|window opacity {n}|set transparency to {n}", (0.5, 0.6, 0.7, 0.8, 0.85, 0.9, 0.95), lambda n: _both(*OPACITY, n))
    yield from numbers("set", "corner radius {n}|rounding {n}|set rounding to {n}|round corners {n}px|{n}px rounded corners|corner rounding {n}|window radius {n}",
                       (0, 2, 4, 5, 6, 8, 10, 12, 14, 16, 20), lambda n: _set("decoration.rounding", n))
    yield from numbers("set", "border width {n}|border size {n}|borders {n}px|{n}px border|border thickness {n}|set border to {n} pixels|window border {n}",
                       (1, 2, 3, 4, 5, 6, 8), lambda n: _set("general.border_size", n))
    yield from numbers("set", "key repeat rate {n}|repeat rate {n}|set key repeat to {n}|key repeat {n} per second|keyboard repeat rate {n}",
                       (15, 20, 25, 30, 35, 40, 45, 50, 60, 80), lambda n: _set("input.repeat_rate", n))
    yield from numbers("set", "repeat delay {n}|key repeat delay {n}ms|set repeat delay to {n}|key repeat delay {n}|repeat delay {n} ms",
                       (150, 200, 250, 300, 350, 400, 500, 600), lambda n: _set("input.repeat_delay", n))
    yield from numbers("set", "blur size {n}|set blur to {n}|blur strength {n}|blur radius {n}", (2, 4, 6, 8, 10, 12), lambda n: _set("decoration.blur.size", n))
    yield from numbers("set", "lock after {n} min|lock after {n} minutes|auto lock {n} minutes|lock screen after {n} minutes|auto-lock in {n} min|lock when idle for {n} minutes",
                       (1, 2, 3, 4, 5, 10, 15, 20, 30, 45, 60), lambda n: _set("idle.lock", f"{n}m"))
    yield from numbers("set", "screensaver after {n} minutes|screensaver in {n} min|start screensaver after {n} minutes|screensaver timeout {n} minutes",
                       (1, 2, 3, 5, 10, 15, 20, 30), lambda n: _set("idle.screensaver", f"{n}m"))
    yield from numbers("cmd", "scale {n}|scaling {n}|set scaling to {n}|display scale {n}|{n}x scaling|scale to {n}x|set display scale to {n}|set the display scale to exactly {n}",
                       more.SCALES, lambda n: _cmd("hyprland", "monitor", "scaling", n))
    for percent, scale in ((100, "1"), (125, "1.25"), (150, "1.5"), (175, "1.75"), (200, "2")):
        for frame in ("{n}% scaling", "scale {n}%", "set scaling to {n} percent", "display scaling {n}%"):
            yield "cmd", frame.format(n=percent), _cmd("hyprland", "monitor", "scaling", scale)
    for key, which in (("general.col.active_border", ["border color {c}", "{c} borders", "make the border {c}", "active border {c}", "window border {c}", "{c} window border",
                                                       "change the border color to {c}", "set border color {c}", "focused window border {c}"]),
                       ("general.col.inactive_border", ["inactive border {c}", "inactive border color {c}", "make inactive borders {c}", "unfocused window border {c}"])):
        for color in spec.POLICY["colors"] + more.HEX + [f"#{rng.randrange(16 ** 6):06x}" for _ in range(14)]:
            for frame in rng.sample(which, min(3, len(which))):
                yield "set", frame.format(c=color), _set(key, color.lower() if color.startswith("#") else color)
    for code, name in LANGUAGES.items():
        for frame in ("{n} keyboard", "{n} keyboard layout", "keyboard layout {c}", "switch keyboard to {n}", "keyboard to {n}", "use the {n} layout", "change keyboard layout to {n}"):
            yield "set", frame.format(n=name, c=code), _set("input.kb_layout", code)
        for frame in ("add {n} keyboard", "add {n} layout", "add a {n} keyboard layout", "also {n} keyboard", "add {c} layout", "add {n} as a second keyboard layout"):
            yield "set", frame.format(n=name, c=code), _set("input.kb_layout", "+" + code)
        for frame in ("remove {n} keyboard", "remove the {n} layout", "drop {n} layout"):
            yield "set", frame.format(n=name, c=code), _set("input.kb_layout", "-" + code)

    # One key presses another, alone and two or three to a request.
    for _ in range(900):
        action, text = remap_part(rng, REMAP_FRAMES, set())
        yield "remap", text, wire.render(action)
    for n in range(700):
        taken, parts = set(), []
        parts.append(remap_part(rng, REMAP_FRAMES, taken))
        for _ in range(1 if n % 4 else 2):
            parts.append(remap_part(rng, REMAP_TAILS if rng.random() < 0.75 else REMAP_FRAMES, taken))
        joiners = [" and ", " and ", " and ", ", ", ", and ", " and also ", "; ", " and then "]
        text = parts[0][1]
        for i, (_, part) in enumerate(parts[1:], 1):
            text += (", " if len(parts) == 3 and i == 1 and rng.random() < 0.6 else rng.choice(joiners)) + part
        yield "remap", text, wire.render([action for action, _ in parts])
    for _ in range(260):
        keys, typed = remap_source(rng)
        sent, said = rng.choice(more.SENT_KEYS)
        mods = rng.choice([[], [], [], ["CTRL"], ["SHIFT"], ["ALT"]])
        chord = " + ".join(mods + [sent])
        if chord != keys:
            frame = rng.choice(["remap {k} to {t}", "map {k} to {t}", "{k} to {t}", "make {k} send {t}", "{k} should press {t}", "{k} = {t}", "make {k} act as {t}", "{k} sends {t}"])
            yield "remap", frame.format(k=typed, t=typed_keys(rng, mods, sent)), wire.render(wire.remap(keys, chord))

    for name, phrases in DOES.items():
        for phrase in phrases.split("|"):
            for _ in range(3):
                keys, typed = some_keys(rng)
                yield "do", rng.choice(BIND_FRAMES).format(k=typed, v=phrase), wire.render(wire.do(keys, name))
    for n in range(1, 11):
        for phrase, name in ((f"switch to workspace {n}", f"workspace-{n}"), (f"go to workspace {n}", f"workspace-{n}"), (f"workspace {n}", f"workspace-{n}"),
                             (f"move window to workspace {n}", f"window-to-workspace-{n}"), (f"send the window to workspace {n}", f"window-to-workspace-{n}"),
                             (f"move the active window to workspace {n}", f"window-to-workspace-{n}")):
            for _ in range(2):
                keys, typed = some_keys(rng)
                yield "do", rng.choice(BIND_FRAMES).format(k=typed, v=phrase), wire.render(wire.do(keys, name))
    for argv, phrases in RUNS:
        for phrase in phrases.split("|"):
            for _ in range(4):
                keys, typed = some_keys(rng)
                yield "run", rng.choice(BIND_FRAMES).format(k=typed, v=phrase), wire.render(wire.run(keys, *argv))
    for _ in range(320):
        keys, typed = some_keys(rng)
        yield "unbind", rng.choice(UNBIND_FRAMES).format(k=typed), wire.render(wire.unbind(keys))

    for _ in range(900):
        name = made_file(rng)
        yield "bg", rng.choice(BG_FRAMES).format(x=name), _cmd("theme", "bg", "set", name)
    apps = spec.MORE_APPS + [name for name, _ in spec.APPS if " " not in name and name.isalnum()]
    for _ in range(420):
        name = rng.choice(apps)
        typed = rng.choice([name, name.lower()])
        yield "start", rng.choice(START_FRAMES).format(x=typed), wire.render(wire.start(name.lower()))
    for _ in range(260):
        name = rng.choice(apps)
        typed = rng.choice([name, name.lower()])
        if rng.random() < 0.6:
            yield "dock", rng.choice(PIN_FRAMES).format(x=typed), _cmd("dock", "pin", name.lower())
        else:
            yield "dock", rng.choice(UNPIN_FRAMES).format(x=typed), _cmd("dock", "unpin", name.lower())
    for _ in range(160):
        link = made_repo(rng)
        frame = rng.choice(["install theme {x}", "install the theme from {x}", "add theme {x}", "theme install {x}", "install {x} as a theme",
                            "get the theme at {x}", "install this theme {x}", "{x} install this theme", "add the omarchy theme {x}"])
        yield "themeinstall", frame.format(x=link), _cmd("theme", "install", link)


def rows(rng, skip):
    """Yields (key, request, answer). The answer is None when the item named by `key` has it. `skip` holds lowercase texts to leave out."""
    said = lambda t: "please" in t.split()
    polite = [lambda t: t if said(t) else t + " please", lambda t: t if said(t) else "please " + t, lambda t: t[:1].upper() + t[1:], lambda t: t if said(t) else t + " pls"]
    for key, texts in COMMANDS.items():
        for text in texts.split("|"):
            for form in dict.fromkeys((text, rng.choice(polite)(text))):
                if form.lower() not in skip:
                    yield key, form, None
    for answer, texts in EXTRA:
        for text in texts.split("|"):
            for form in dict.fromkeys((text, rng.choice(polite)(text))):
                if form.lower() not in skip:
                    yield "typed", form, answer
    named = {}
    for label, text, answer in patterned(rng):
        # A background's name is copied as typed, so the same words in another
        # case have another answer. build.py drops every row of such a text,
        # so the first one stands.
        if label == "bg" and named.setdefault(text.lower(), answer) != answer:
            continue
        if text.lower() not in skip:
            yield "typed." + label, text, answer
