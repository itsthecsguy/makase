"""What Makase can do, in plain words, and the pools examples are drawn from.

Every answer here is built from `policy.json`, which the binary prints with
`makase policy`. An item is one thing a user might want. The teacher model
writes many ways of asking for it (`gen.py`), and then has to pick it back out
of a line-up of near misses (`verify.py`) before it counts.
"""

import json
import pathlib
import random
import re
import sys

import more
import wire

HERE = pathlib.Path(__file__).parent
POLICY = json.loads((HERE / "policy.json").read_text())
RULES = {" ".join(r["prefix"]): r for r in POLICY["rules"]}

# ---------------------------------------------------------------- pools

# The 24 themes a stock Omarchy 4.5 reports, in the order it prints them.
STOCK_THEMES = [
    "Catppuccin", "Catppuccin Latte", "Ethereal", "Everforest", "Flexoki Light", "Gruvbox", "Hackerman",
    "Jade Horse", "Kanagawa", "Last Horizon", "Lumon", "Lupine", "Matte Black", "Miasma", "Nord", "Osaka Jade",
    "Retro 82", "Ristretto", "Rose Pine", "Solitude", "Starship", "Tokyo Night", "Vantablack", "White",
]
EXTRA_THEMES = [
    "Dracula", "Solarized Dark", "Solarized Light", "One Dark", "Monokai", "Ayu Dark", "Ayu Mirage", "Nightfox",
    "Oxocarbon", "Synthwave 84", "Cyberpunk", "Material Ocean", "Palenight", "Horizon", "Moonlight", "Poimandres",
    "Vesper", "Rose Pine Dawn", "Rose Pine Moon", "Catppuccin Frappe", "Catppuccin Macchiato", "Everblush",
    "Kanagawa Dragon", "Kanagawa Lotus", "Github Dark", "Github Light", "Tokyo Storm", "Night Owl", "Zenburn",
    "Nordic", "Aura", "Bamboo", "Melange", "Mellow", "Sonokai", "Iceberg", "Paper", "Sakura", "Midnight",
    "Forest", "Ocean", "Sunset", "Mars", "Arctic", "Monochrome", "Cobalt", "Tomorrow Night", "Gotham", "Andromeda",
    "Embark", "Fleet", "Oceanic Next", "Shades of Purple", "Snazzy", "Spaceduck", "Bluloco", "Citylights",
]
THEMES = STOCK_THEMES + EXTRA_THEMES

STOCK_FONTS = ["Adwaita Mono", "JetBrainsMono Nerd Font", "Liberation Mono", "Nimbus Mono PS", "iA Writer Mono S"]
EXTRA_FONTS = [
    "CaskaydiaMono Nerd Font", "FiraCode Nerd Font", "Hack Nerd Font", "MesloLGS Nerd Font", "Iosevka Nerd Font",
    "Cascadia Code", "Source Code Pro", "Ubuntu Mono", "DejaVu Sans Mono", "Fira Mono", "IBM Plex Mono",
    "Roboto Mono", "Victor Mono", "Geist Mono", "Commit Mono", "Monaspace Neon", "Berkeley Mono", "Maple Mono",
    "Comic Mono", "Terminus", "Inconsolata", "Space Mono", "Noto Sans Mono", "BlexMono Nerd Font",
    "Departure Mono", "0xProto Nerd Font", "ZedMono Nerd Font", "Lilex Nerd Font", "Anonymous Pro", "Courier Prime",
    "Fantasque Sans Mono", "Monoid", "Recursive Mono", "Hasklig", "Julia Mono", "Sometype Mono",
]
FONTS = STOCK_FONTS + EXTRA_FONTS

# Keybinding targets: (spoken name, value, label).
LAUNCHERS = [
    ("the default web browser", "browser", "Browser"),
    ("the terminal", "terminal", "Terminal"),
    ("the default text editor", "editor", "Editor"),
    ("the file manager (Files, Nautilus)", "nautilus", "File manager"),
    ("Spotify", "spotify", "Spotify"),
    ("Signal messenger", "signal", "Signal"),
    ("1Password", "1password", "1Password"),
]
MENUS = [
    ("the main Omarchy menu", "root", "Omarchy menu"),
    ("the app launcher menu", "apps", "Apps"),
    ("the capture menu (screenshots and screen recording)", "capture", "Capture menu"),
    ("the toggle menu", "toggle", "Toggle menu"),
    ("the hardware menu", "hardware", "Hardware menu"),
    ("the system menu (lock, restart, shut down)", "system", "System menu"),
    ("the background (wallpaper) menu", "background", "Background menu"),
    ("the theme menu", "theme", "Theme menu"),
    ("the share menu", "share", "Share menu"),
]
PANELS = [
    ("the clipboard history panel", "omarchy.clipboard", "Clipboard"),
    ("the emoji picker", "omarchy.emojis", "Emojis"),
    ("the audio panel", "omarchy.audio", "Audio"),
    ("the Bluetooth panel", "omarchy.bluetooth", "Bluetooth"),
    ("the monitor panel", "omarchy.monitor", "Monitor"),
    ("the clock panel", "omarchy.clock", "Clock"),
    ("the network (Wi-Fi) panel", "omarchy.network", "Network"),
    ("the power (battery) panel", "omarchy.power", "Power"),
]
APPS = [
    ("Obsidian", "obsidian"), ("Discord", "discord"), ("Steam", "steam"), ("GIMP", "gimp"), ("Inkscape", "inkscape"),
    ("Blender", "blender"), ("VLC", "vlc"), ("mpv", "mpv"), ("OBS", "obs"), ("Thunderbird", "thunderbird"),
    ("Zed", "zed"), ("Kitty", "kitty"), ("Alacritty", "alacritty"), ("Ghostty", "ghostty"), ("Firefox", "firefox"),
    ("Chromium", "chromium"), ("Slack", "slack"), ("Zoom", "zoom"), ("Krita", "krita"), ("Audacity", "audacity"),
    ("Kdenlive", "kdenlive"), ("LocalSend", "localsend"), ("Typora", "typora"), ("Pinta", "pinta"),
    ("Zathura", "zathura"), ("Evince", "evince"), ("VS Code", "code"), ("Cursor", "cursor"), ("Brave", "brave"),
    ("LibreOffice", "libreoffice"), ("qBittorrent", "qbittorrent"), ("Lutris", "lutris"), ("Heroic", "heroic"),
    ("Bitwarden", "bitwarden"), ("KeePassXC", "keepassxc"), ("Darktable", "darktable"), ("Godot", "godot"),
    ("Thunar", "thunar"), ("Dolphin", "dolphin"), ("Emacs", "emacs"), ("Foot", "foot"), ("Element", "element-desktop"),
    ("Telegram", "telegram-desktop"), ("Calibre", "calibre"), ("Shotcut", "shotcut"), ("Handbrake", "ghb"),
    ("Postman", "postman"), ("DBeaver", "dbeaver"), ("Insomnia", "insomnia"), ("Anki", "anki"), ("Logseq", "logseq"),
    ("Joplin", "joplin"), ("Xournal++", "xournalpp"), ("Omawrite", "omawrite"), ("Omacalc", "omacalc"),
    ("Vesktop", "vesktop"), ("Zotero", "zotero"), ("Ardour", "ardour"), ("FreeCAD", "freecad"), ("Rnote", "rnote"),
]
TUIS = [
    ("btop", "btop"), ("htop", "htop"), ("lazygit", "lazygit"), ("lazydocker", "lazydocker"), ("Neovim", "nvim"),
    ("yazi", "yazi"), ("ranger", "ranger"), ("ncdu", "ncdu"), ("cliamp", "cliamp"), ("impala", "impala"),
    ("bluetui", "bluetui"), ("wiremix", "wiremix"), ("k9s", "k9s"), ("neomutt", "neomutt"), ("newsboat", "newsboat"),
    ("cmus", "cmus"), ("ncspot", "ncspot"), ("tmux", "tmux"), ("Vim", "vim"), ("Helix", "hx"), ("nvtop", "nvtop"),
    ("gdu", "gdu"), ("tig", "tig"), ("calcurse", "calcurse"), ("weechat", "weechat"), ("irssi", "irssi"),
    ("aerc", "aerc"), ("lf", "lf"), ("nnn", "nnn"), ("glances", "glances"), ("opencode", "opencode"),
]
SITES = [
    ("YouTube", "https://youtube.com"), ("GitHub", "https://github.com"), ("Gmail", "https://mail.google.com"),
    ("ChatGPT", "https://chatgpt.com"), ("Claude", "https://claude.ai"), ("Grok", "https://grok.com"),
    ("X", "https://x.com"), ("Reddit", "https://reddit.com"), ("WhatsApp", "https://web.whatsapp.com"),
    ("Google Calendar", "https://calendar.google.com"), ("Google Maps", "https://maps.google.com"),
    ("Google Photos", "https://photos.google.com"), ("Google Drive", "https://drive.google.com"),
    ("Google Docs", "https://docs.google.com"), ("Notion", "https://notion.so"), ("Linear", "https://linear.app"),
    ("Figma", "https://figma.com"), ("Hacker News", "https://news.ycombinator.com"), ("HEY", "https://app.hey.com"),
    ("Basecamp", "https://basecamp.com"), ("Netflix", "https://netflix.com"), ("Twitch", "https://twitch.tv"),
    ("LinkedIn", "https://linkedin.com"), ("Wikipedia", "https://wikipedia.org"), ("Amazon", "https://amazon.com"),
    ("Spotify Web", "https://open.spotify.com"), ("Discord Web", "https://discord.com/app"),
    ("Telegram Web", "https://web.telegram.org"), ("Proton Mail", "https://mail.proton.me"),
    ("Outlook", "https://outlook.com"), ("Trello", "https://trello.com"), ("Jira", "https://atlassian.net"),
    ("GitLab", "https://gitlab.com"), ("Stack Overflow", "https://stackoverflow.com"), ("Vercel", "https://vercel.com"),
    ("Cloudflare", "https://dash.cloudflare.com"), ("Hugging Face", "https://huggingface.co"),
    ("Perplexity", "https://perplexity.ai"), ("Gemini", "https://gemini.google.com"), ("Bluesky", "https://bsky.app"),
    ("Mastodon", "https://mastodon.social"), ("Instagram", "https://instagram.com"), ("Facebook", "https://facebook.com"),
    ("Messenger", "https://messenger.com"), ("Duolingo", "https://duolingo.com"), ("Todoist", "https://todoist.com"),
    ("Fastmail", "https://app.fastmail.com"), ("Substack", "https://substack.com"), ("Excalidraw", "https://excalidraw.com"),
    ("Monkeytype", "https://monkeytype.com"), ("Lichess", "https://lichess.org"), ("Chess.com", "https://chess.com"),
    ("Apple Music", "https://music.apple.com"), ("YouTube Music", "https://music.youtube.com"),
    ("SoundCloud", "https://soundcloud.com"), ("Zoom Web", "https://app.zoom.us"), ("Slack Web", "https://app.slack.com"),
    ("Canva", "https://canva.com"), ("Miro", "https://miro.com"), ("Asana", "https://app.asana.com"),
]
# Sites the model cannot know. The request has to spell out the address.
PLAIN_URLS = [
    ("Acme", "https://app.acme.io"), ("Tallyboard", "https://tallyboard.com"), ("Mossy", "https://mossy.dev/dashboard"),
    ("Kettle", "https://kettle.app"), ("Fernwood", "https://intranet.fernwood.org"), ("Lumio", "https://lumio.so"),
    ("Quillpad", "https://quillpad.net"), ("Brightdesk", "https://brightdesk.co"), ("Novatrack", "https://novatrack.io/board"),
    ("Paperhill", "https://paperhill.com/inbox"), ("Driftlog", "https://driftlog.app"), ("Stackyard", "https://stackyard.dev"),
    ("Hollowbrook", "https://hollowbrook.cloud"), ("Pinecrest", "https://portal.pinecrest.edu"), ("Zentime", "https://zentime.app/week"),
    ("Orbitly", "https://orbitly.com"), ("Graphbook", "https://graphbook.org"), ("Tidepool", "https://tidepool.work"),
    ("Sundial", "https://sundial.tools"), ("Marrow", "https://marrow.fm"), ("Cobaltline", "https://cobaltline.net/status"),
    ("Wickerpost", "https://wickerpost.com"), ("Gridnote", "https://gridnote.io"), ("Harborview", "https://harborview.tech/admin"),
    ("Plumtree", "https://plumtree.xyz"), ("Bytefield", "https://bytefield.dev/docs"), ("Roadmapr", "https://roadmapr.app"),
    ("Clearlake", "https://clearlake.health"), ("Nimbusdesk", "https://nimbusdesk.com/tickets"), ("Oakmail", "https://oakmail.org"),
]

# Names a request can be rewritten around, so the model learns to copy a name
# it has never seen instead of reaching for a familiar one. For these the
# command is the name in lowercase. Names used in testset.jsonl stay out of
# these lists, so the test still measures names the model never saw.
MORE_APPS = """Audacious Amberol Lollypop Rhythmbox Clementine Strawberry Celluloid Totem Kodi Stremio Geary
Evolution Mailspring Betterbird Fractal Nheko Hexchat Polari Pidgin Dino Gajim Mumble Remmina Virtualbox Bottles
Prismlauncher Retroarch Gparted Baobab Bleachbit Timeshift Grsync Filezilla Transmission Deluge Fragments Meld Ghex
Gitg Gitkraken Geany Kate Gedit Mousepad Lapce Neovide Bluefish Arduino Kicad Fritzing Openscad Librecad Cura
Prusaslicer Orcaslicer Meshlab Scribus Abiword Gnumeric Onlyoffice Okular Foliate Sioyek Mupdf Shotwell Digikam
Gthumb Rawtherapee Mypaint Aseprite Pixelorama Synfig Flowblade Pitivi Openshot Natron Lmms Hydrogen Musescore
Rosegarden Qtractor Carla Helvum Easyeffects Qpwgraph Cheese Guvcview Peek Kooha Flameshot Ksnip Shutter Copyq
Seahorse Nextcloud Dropbox Megasync Stellarium Celestia Marble Qgis Gnucash Homebank Electrum Wireshark Zenmap
Solaar Piper Openrgb Corectrl Psensor Hardinfo Qalculate Speedcrunch Planner Errands Notesnook Zettlr Marktext
Ghostwriter Apostrophe Trilium Cherrytree Xmind Freeplane Minder Drawio Akira Fontforge Warp Motrix Librewolf
Waterfox Floorp Vivaldi Opera Epiphany Falkon Qutebrowser Nyxt Midori Tangram Wike Amfora Bruno Zeal Hoppscotch
Beekeeper Mixxx Spotube Tauon Feishin Jellyfin Parsec Moonlight Sunshine Rustdesk Anydesk Kdeconnect Scrcpy""".split()
MORE_TUIS = """btm gotop zenith ctop dive lazysql lazynpm gitui mc vifm broot xplr joshuto ncmpcpp mocp musikcube
termusic cava cmatrix fastfetch bluetuith nmtui pulsemixer alsamixer ncpamixer bandwhich nethogs iftop bmon mtr
gping termshark kdash oxker taskell calcure khal wordgrinder micro nano kak amp mutt alpine meli tut gomuks iamb
senpai profanity discordo nchat w3m lynx browsh elinks newsraft nom tuir cointop ticker tickrs mop sampler powertop
iotop atop nmon bashtop dua diskonaut clifm visidata lazyjj jjui harlequin pgcli mycli litecli iredis posting atac
slumber scli toot jrnl nb pass gopass hledger-ui tmuxp byobu screen emacsclient crush codex aider""".split()
MORE_SITES = [
    ("DuckDuckGo", "https://duckduckgo.com"), ("Google", "https://google.com"),
    ("Bing", "https://bing.com"), ("Pinterest", "https://pinterest.com"), ("TikTok", "https://tiktok.com"),
    ("Threads", "https://threads.net"), ("Tumblr", "https://tumblr.com"), ("Medium", "https://medium.com"),
    ("Lobsters", "https://lobste.rs"), ("Product Hunt", "https://producthunt.com"), ("Stripe", "https://dashboard.stripe.com"),
    ("PayPal", "https://paypal.com"), ("Wise", "https://wise.com"), ("Coinbase", "https://coinbase.com"),
    ("Calendly", "https://calendly.com"), ("Dropbox", "https://dropbox.com"), ("OneDrive", "https://onedrive.live.com"),
    ("iCloud", "https://icloud.com"), ("Proton Drive", "https://drive.proton.me"), ("Proton Calendar", "https://calendar.proton.me"),
    ("Yahoo Mail", "https://mail.yahoo.com"), ("Google Meet", "https://meet.google.com"), ("Google Keep", "https://keep.google.com"),
    ("Google Sheets", "https://sheets.google.com"), ("Google Slides", "https://slides.google.com"),
    ("Google Translate", "https://translate.google.com"), ("Google News", "https://news.google.com"),
    ("DeepL", "https://deepl.com"), ("Wolfram Alpha", "https://wolframalpha.com"), ("Overleaf", "https://overleaf.com"),
    ("Replit", "https://replit.com"), ("CodePen", "https://codepen.io"), ("StackBlitz", "https://stackblitz.com"),
    ("Kaggle", "https://kaggle.com"), ("Colab", "https://colab.research.google.com"), ("arXiv", "https://arxiv.org"),
    ("Sentry", "https://sentry.io"), ("Netlify", "https://app.netlify.com"), ("Railway", "https://railway.app"),
    ("Supabase", "https://supabase.com/dashboard"), ("Firebase", "https://console.firebase.google.com"),
    ("AWS Console", "https://console.aws.amazon.com"), ("Azure Portal", "https://portal.azure.com"),
    ("DigitalOcean", "https://cloud.digitalocean.com"), ("npm", "https://npmjs.com"), ("PyPI", "https://pypi.org"),
    ("Docker Hub", "https://hub.docker.com"), ("MDN", "https://developer.mozilla.org"), ("Regex101", "https://regex101.com"),
    ("Bitbucket", "https://bitbucket.org"), ("Codeberg", "https://codeberg.org"), ("Mistral", "https://chat.mistral.ai"),
    ("Copilot", "https://copilot.microsoft.com"), ("DeepSeek", "https://chat.deepseek.com"), ("Poe", "https://poe.com"),
    ("OpenRouter", "https://openrouter.ai"), ("Midjourney", "https://midjourney.com"), ("Suno", "https://suno.com"),
    ("Raindrop", "https://app.raindrop.io"), ("Readwise", "https://readwise.io"), ("Instapaper", "https://instapaper.com"),
    ("Feedly", "https://feedly.com"), ("Goodreads", "https://goodreads.com"), ("Letterboxd", "https://letterboxd.com"),
    ("IMDb", "https://imdb.com"), ("Disney+", "https://disneyplus.com"), ("Prime Video", "https://primevideo.com"),
    ("Hulu", "https://hulu.com"), ("Plex", "https://app.plex.tv"), ("Crunchyroll", "https://crunchyroll.com"),
    ("Tidal", "https://listen.tidal.com"), ("Deezer", "https://deezer.com"), ("Bandcamp", "https://bandcamp.com"),
    ("Strava", "https://strava.com"), ("Airbnb", "https://airbnb.com"), ("eBay", "https://ebay.com"), ("Etsy", "https://etsy.com"),
    ("Khan Academy", "https://khanacademy.org"), ("Coursera", "https://coursera.org"), ("Udemy", "https://udemy.com"),
    ("LeetCode", "https://leetcode.com"), ("Keybr", "https://keybr.com"), ("BBC", "https://bbc.com"),
    ("The Verge", "https://theverge.com"), ("Ars Technica", "https://arstechnica.com"), ("Windy", "https://windy.com"),
    ("Speedtest", "https://speedtest.net"), ("Photopea", "https://photopea.com"), ("tldraw", "https://tldraw.com"),
    ("Whimsical", "https://whimsical.com"), ("ClickUp", "https://app.clickup.com"), ("Airtable", "https://airtable.com"),
    ("Coda", "https://coda.io"), ("Workflowy", "https://workflowy.com"), ("TickTick", "https://ticktick.com"),
    ("Toggl", "https://track.toggl.com"), ("Loom", "https://loom.com"), ("Teams", "https://teams.microsoft.com"),
    ("Pocket Casts", "https://pocketcasts.com"), ("Overcast", "https://overcast.fm"), ("Zulip", "https://zulipchat.com"),
]

MOD_SETS = [
    (["SUPER"], 30), (["SUPER", "SHIFT"], 30), (["SUPER", "CTRL"], 12), (["SUPER", "ALT"], 10), (["CTRL", "ALT"], 6),
    (["SUPER", "SHIFT", "ALT"], 4), (["SUPER", "SHIFT", "CTRL"], 3), (["SUPER", "CTRL", "ALT"], 3),
    (["SHIFT", "CTRL"], 1), (["SHIFT", "ALT"], 1),
]
# (key as Hyprland names it, how to say it to the teacher)
NAMED_KEYS = [
    ("RETURN", "Enter"), ("SPACE", "Space"), ("TAB", "Tab"), ("ESCAPE", "Escape"), ("BACKSPACE", "Backspace"),
    ("DELETE", "Delete"), ("HOME", "Home"), ("END", "End"), ("COMMA", "comma"), ("PERIOD", "period"),
    ("SLASH", "slash"), ("SEMICOLON", "semicolon"), ("MINUS", "minus"), ("EQUAL", "equals"), ("LEFT", "left arrow"),
    ("RIGHT", "right arrow"), ("UP", "up arrow"), ("DOWN", "down arrow"),
]
KEYS = (
    [(c, c) for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ"] * 4
    + [(c, c) for c in "0123456789"] * 2
    + [(f"F{n}", f"F{n}") for n in range(1, 13)]
    + NAMED_KEYS
)
MOD_WORDS = {"SUPER": "Super", "SHIFT": "Shift", "CTRL": "Ctrl", "ALT": "Alt"}

TASKS = [
    "call mom", "take out the trash", "check the oven", "stand up and stretch", "join the standup", "drink water",
    "move the car", "send the invoice", "pick up the kids", "start the laundry", "take my meds", "check the build",
    "reply to Sam", "water the plants", "book the flights", "feed the cat", "stop working", "go for a walk",
    "leave for the airport", "check on the deploy", "switch the laundry", "call the dentist", "eat lunch",
    "review the PR", "pay rent", "take a break", "charge my phone", "turn off the stove", "meeting with Priya",
    "pick up the package", "text Alex back", "back up the laptop", "rest my eyes", "start dinner", "tea is ready",
    "end the call", "submit the timesheet", "renew the domain", "walk the dog", "order groceries", "stretch",
    "pizza", "check email", "merge the branch", "call the bank", "wrap up", "leave for the gym", "bedtime",
    "restart the server", "take the bread out", "pomodoro done", "post the update", "check the 3D print",
    "unmute myself", "refill coffee", "close the tickets", "ping the team", "practice guitar", "study Spanish",
]

BROWSERS = {"chromium": "Chromium", "chrome": "Google Chrome", "brave": "Brave", "brave-origin": "Brave Origin",
            "edge": "Microsoft Edge", "firefox": "Firefox", "zen": "Zen Browser"}
TERMINALS = {"alacritty": "Alacritty", "foot": "Foot", "ghostty": "Ghostty", "kitty": "Kitty"}
EDITORS = {"code": "VS Code", "cursor": "Cursor", "zed": "Zed", "sublime_text": "Sublime Text", "helix": "Helix",
           "vim": "Vim", "emacs": "Emacs", "nvim": "Neovim"}

# ---------------------------------------------------------------- vocabulary notes for the teacher

V_BAR = "People call the bar: the bar, top bar, status bar, panel, taskbar or waybar."
V_DOCK = "The dock is the row of app icons. People call it the dock or app dock. It is not the bar."
V_TOGGLE = "This setting is a plain toggle, so asking to turn it on, turn it off or toggle it all mean this."
V_SUPER = ("People may call the Super key super, win, windows key, meta or mod. "
           "They may write combos as super+shift+e, Super Shift E, win-e, or in words.")

# ---------------------------------------------------------------- fixed commands

def _sides(prefix, group, what, vocab):
    return [(prefix + [s], group, f"Move {what} to the {s} edge of the screen.", vocab) for s in ("top", "bottom", "left", "right")]


def _switch(prefix, group, toggle, on, off, vocab="", bare=True):
    return [
        (prefix if bare else prefix + ["toggle"], group, toggle + " The user does not say whether it should end up on or off, only to toggle or switch it.", vocab),
        (prefix + ["on"], group, on, vocab),
        (prefix + ["off"], group, off, vocab),
    ]


FIXED = (
    _sides(["bar", "position"], "bar", "the bar", V_BAR)
    + [
        (["bar", "background", "opaque"], "bar", "Give the bar a solid, opaque background.", V_BAR),
        (["bar", "background", "glassy"], "bar", "Give the bar a glassy, blurred see-through background.", V_BAR),
        (["bar", "background", "none"], "bar", "Remove the bar's background so only its contents show.", V_BAR),
    ]
    + [(["toggle", "bar"], "bar", "Toggle whether the bar is shown. The user does not say whether it should end up shown or hidden.", V_BAR)]
    + _sides(["dock", "position"], "dock", "the dock", V_DOCK)
    + [
        (["dock", "autohide", "on"], "dock", "Make the dock hide itself automatically when it is not in use.", V_DOCK),
        (["dock", "autohide", "off"], "dock", "Keep the dock always visible. Stop it from auto-hiding.", V_DOCK),
        (["hyprland", "corners", "sharp"], "window", "Make window corners sharp and square.", ""),
        (["hyprland", "corners", "rounded"], "window", "Make window corners rounded.", ""),
        (["hyprland", "corners", "theme"], "window", "Let the theme decide the window corner style again (back to the theme's own corners).", ""),
        (["hyprland", "window", "transparency", "opaque"], "window", "Make windows fully opaque, with no transparency.", ""),
        (["hyprland", "window", "transparency", "transparent"], "window", "Make windows see-through (transparent), without asking for a glass or blur effect.", ""),
        (["hyprland", "window", "transparency", "glassy"], "window", "Make windows glassy: see-through with a frosted blur.", ""),
        (["hyprland", "window", "gaps", "toggle"], "window", "Toggle the gaps (spacing) between windows.", "This is a plain toggle, so removing the gaps, bringing them back, or toggling them all mean this. No gap size is given."),
        (["hyprland", "workspace", "layout", "default", "dwindle"], "layout", "Make dwindle (normal tiling) the default workspace layout.", ""),
        (["hyprland", "workspace", "layout", "default", "scrolling"], "layout", "Make the scrolling layout the default: windows in a strip that scrolls sideways, like niri.", ""),
        (["hyprland", "workspace", "layout", "default", "floating"], "layout", "Make floating windows the default layout.", ""),
        (["hyprland", "monitor", "scaling", "up"], "scale", "Raise the display scaling one step, so everything on screen gets bigger.", "This is about the whole screen, not only text."),
        (["hyprland", "monitor", "scaling", "down"], "scale", "Lower the display scaling one step, so everything on screen gets smaller and more fits.", "This is about the whole screen, not only text."),
    ]
    + _switch(["toggle", "animations"], "window", "Toggle window animations.", "Turn window animations on.", "Turn window animations off.")
    + _switch(["toggle", "fullscreen", "desktop"], "bar", "Toggle full screen desktop mode.", "Turn on full screen desktop mode.", "Turn off full screen desktop mode.",
              "Full screen desktop mode hides the bar and removes window gaps. People also call it zen mode or distraction-free mode.")
    + [
        (["toggle", "nightlight"], "screen", "Toggle the night light, the warm screen tint that cuts blue light.", V_TOGGLE),
        (["brightness", "display", "+10%"], "screen", "Make the screen a bit brighter. No exact level is given.", ""),
        (["brightness", "display", "10%-"], "screen", "Make the screen a bit dimmer. No exact level is given.", ""),
        (["brightness", "keyboard", "up"], "screen", "Make the keyboard backlight brighter.", ""),
        (["brightness", "keyboard", "down"], "screen", "Make the keyboard backlight dimmer.", ""),
        (["brightness", "keyboard", "off"], "screen", "Turn the keyboard backlight off.", ""),
        (["audio", "output", "volume", "raise"], "audio", "Turn the volume up a step. No exact level is given.", ""),
        (["audio", "output", "volume", "lower"], "audio", "Turn the volume down a step. No exact level is given.", ""),
        (["audio", "output", "volume", "mute-toggle"], "audio", "Mute or unmute the speakers.", "This is a toggle, so mute, unmute and toggle mute all mean this."),
        (["audio", "input", "mute"], "audio", "Mute or unmute the microphone.", "This is a toggle, so mute the mic, unmute the mic and toggle the mic all mean this."),
    ]
    + _switch(["bluetooth", "power"], "device", "Toggle Bluetooth.", "Turn Bluetooth on.", "Turn Bluetooth off.", bare=False)
    + _switch(["toggle", "touchpad"], "device", "Toggle the touchpad.", "Turn the touchpad on.", "Turn the touchpad off (disable it).")
    + [
        (["toggle", "idle", "stay-awake"], "power", "Keep the computer awake: stop it from locking, dimming or sleeping when idle.", "People also call this caffeine mode."),
        (["toggle", "idle", "allow-idle"], "power", "Let the computer lock and sleep when idle again. Turn stay-awake off.", ""),
        (["toggle", "idle"], "power", "Toggle stay-awake mode. The user does not say whether it should end up on or off.", "Stay-awake mode stops the computer from locking or sleeping when idle."),
        (["toggle", "notification", "silencing"], "power", "Toggle do not disturb, which silences notifications.", V_TOGGLE),
        (["reminder", "show"], "reminder", "Show the reminders that are waiting.", ""),
        (["reminder", "clear"], "reminder", "Clear all reminders.", ""),
        (["system", "lock"], "power", "Lock the screen now.", ""),
        (["system", "logout"], "power", "Log out of the session.", ""),
        (["system", "reboot"], "power", "Restart the whole computer.", "The request must make clear it is the computer itself that restarts, not one service."),
        (["system", "shutdown"], "power", "Shut the computer down.", ""),
        (["launch", "screensaver"], "power", "Start the screensaver now.", ""),
        (["restart", "wifi"], "restart", "Restart Wi-Fi because it is not working right.", "This restarts the wireless service. It does not join a network."),
        (["restart", "bluetooth"], "restart", "Restart Bluetooth because it is not working right.", "This restarts the Bluetooth service. It does not turn it on or off for good."),
        (["restart", "audio"], "restart", "Restart the audio system because sound is not working right.", ""),
        (["restart", "shell"], "restart", "Restart the desktop shell (the bar and its panels) because it is glitching.", ""),
        (["theme", "bg", "next"], "theme", "Switch to the next background image (wallpaper).", "No particular image is named."),
        (["display", "text", "size", "reset"], "text", "Put the text size back to the default.", ""),
    ]
    + [(["default", "browser", k], "default", f"Make {v} the default web browser.", "") for k, v in BROWSERS.items()]
    + [(["default", "terminal", k], "default", f"Make {v} the default terminal.", "") for k, v in TERMINALS.items()]
    + [(["default", "editor", k], "default", f"Make {v} the default editor.", "") for k, v in EDITORS.items()]
)

# ---------------------------------------------------------------- questions and handoffs

ASK = {
    "theme": ("Which theme?", "The user wants a different theme but names none.", [
        "change the theme", "wants a new look", "wants a dark theme without naming one", "wants a light theme without naming one",
        "wants dark mode", "wants light mode", "pick a different color scheme", "is bored of the current theme"]),
    "font": ("Which font?", "The user wants a different font but names none.", [
        "change the font", "wants a different terminal font", "wants a nicer monospace font", "switch the system font"]),
    "bar_side": ("Which side: top, bottom, left or right?", "The user wants the bar moved but does not say where.", [
        "move the bar", "relocate the status bar", "change where the panel sits", "the bar is in the wrong place"]),
    "dock_side": ("Which side: top, bottom, left or right?", "The user wants the dock moved but does not say where.", [
        "move the dock", "change the dock position", "put the dock somewhere else"]),
    "bar_background": ("Opaque, glassy or none?", "The user wants the bar's background changed but does not say to what.", [
        "change the bar background", "restyle the bar's background", "the bar background should look different"]),
    "corners": ("Sharp, rounded or theme?", "The user wants window corners changed but does not say how.", [
        "change the window corners", "different corner style for windows"]),
    "transparency": ("Opaque, transparent or glassy?", "The user wants window transparency changed but does not say to what.", [
        "change window transparency", "adjust how see-through windows are", "change window opacity"]),
    "layout": ("Dwindle, scrolling or floating?", "The user wants a different default workspace layout but does not say which.", [
        "change the default layout", "use a different window layout", "switch tiling layout"]),
    "text_size": ("What size, from 9 to 20?", "The user wants the text size changed but gives no size, or gives one outside 9 to 20.", [
        "make the text bigger", "make the text smaller", "change the font size", "text is too small to read",
        "text is too large", "set text size to 30", "set text size to 6", "font size 48", "text size 2", "increase font size"]),
    "brightness": ("What brightness, from 1% to 100%?", "The user wants the screen brightness set but gives neither a level nor a direction.", [
        "set the brightness", "change the screen brightness", "adjust brightness", "brightness"]),
    "volume": ("Up, down or mute?", "The user wants the volume changed but gives no direction.", [
        "change the volume", "adjust the volume", "volume", "fix the sound level"]),
    "browser": ("Which browser?", "The user wants a different default browser but names none.", [
        "change my default browser", "use another browser by default", "switch default browser"]),
    "terminal": ("Which terminal?", "The user wants a different default terminal but names none.", [
        "change my default terminal", "use a different terminal emulator by default"]),
    "editor": ("Which editor?", "The user wants a different default editor but names none.", [
        "change my default editor", "set a different default text editor"]),
    "bind_keys": ("Which keys?", "The user wants a keyboard shortcut that opens something, and names what it opens, but gives no key combination.", [
        "a shortcut for the browser", "a hotkey to open Spotify", "a keybinding for the terminal", "a shortcut that opens YouTube",
        "a key to open Obsidian", "a hotkey for btop", "a shortcut for the clipboard history", "a keybind for GitHub",
        "a shortcut to open the theme menu", "a hotkey for Discord", "a keybinding for the file manager", "a shortcut for ChatGPT"]),
    "bind_target": ("What should it open?", "The user names a key combination to bind but does not say what it should open.", [
        "bind Super + E", "set up Super + Shift + K as a shortcut", "use Ctrl + Alt + T for something", "make a keybinding on Super + F9",
        "a new shortcut on Super + Alt + M", "bind Super + period", "assign Super + Ctrl + 7"]),
    "reminder_time": ("In how many minutes?", "The user wants a reminder but gives no delay, or gives a clock time or a date instead of a delay.", [
        "remind me to call mom", "set a reminder", "remind me at 5pm to leave", "reminder for tomorrow morning",
        "remind me later to check the oven", "remind me at noon", "set a reminder for 14:30", "remind me tonight to take out the trash"]),
    "restart": ("Restart what: Wi-Fi, Bluetooth, audio, the shell or the computer?", "The user says to restart but not what.", [
        "restart", "restart it", "just restart", "do a restart of that thing"]),
    "vague": ("What would you like to change?", "The user's text names no setting at all: a greeting, a test, or a vague wish.", [
        "says hello", "types help", "make it look better", "types settings", "types random letters", "fix it",
        "says something is off without saying what", "types test", "wants the desktop to feel nicer", "types a single question mark",
        "asks what this box can do", "types ok", "wants to customize things but names nothing"]),
}

HANDOFF = {
    "open": ("Makase does not open apps or files.", "The user wants an app, a site or a file opened right now, not a setting changed or a shortcut made.", [
        "open Firefox", "launch Spotify", "open the terminal", "start Discord", "open YouTube", "open my downloads folder",
        "run Steam", "open the file manager", "open a new browser window", "launch btop", "open settings", "start OBS",
        "open ~/notes.md", "open the calculator", "go to github.com", "play some music", "open my email", "launch VS Code"]),
    "shell": ("Makase does not run commands or touch files.", "The user wants a shell command run or files changed.", [
        "run ls", "delete my downloads", "make a folder called projects", "git pull", "kill the chrome process", "rename a file",
        "empty the trash", "run a script in my home folder", "show disk usage", "find large files", "copy a file to a USB stick",
        "run sudo pacman -Syu", "check my IP address", "clear the terminal history", "unzip an archive", "chmod a script",
        "list running processes", "ping google.com", "back up my documents", "edit my bashrc", "show free memory", "clone a repo"]),
    "chat": ("Makase only changes desktop settings.", "The user asks a general question or wants writing, code, math or chat, with nothing to change on the desktop.", [
        "the capital of France", "write a Python script", "what the weather is", "a joke", "translate a sentence to Spanish",
        "17 times 23", "summarize an article", "explain what Hyprland is", "who made Omarchy", "write an email to my boss",
        "what time it is in Tokyo", "a recipe for pancakes", "how to exit vim", "a regex for emails", "the meaning of life",
        "what Linux kernel version is newest", "a haiku about rain", "how many days until Christmas", "fix a bug in my code",
        "what your name is", "which model you are", "a good movie to watch", "convert 5 miles to km", "a bash one-liner to count lines"]),
}

# ---------------------------------------------------------------- items

def weighted(rng, pairs):
    total = sum(w for _, w in pairs)
    pick = rng.uniform(0, total)
    for value, w in pairs:
        pick -= w
        if pick <= 0:
            return value
    return pairs[-1][0]


def say_keys(mods, spoken):
    return " + ".join([MOD_WORDS[m] for m in mods] + [spoken])


def minutes_text(n):
    if n % 60 == 0 and n >= 60:
        hours = n // 60
        return f"{n} minutes ({hours} hour{'s' if hours > 1 else ''})"
    if n == 90:
        return "90 minutes (an hour and a half)"
    return f"{n} minute{'s' if n > 1 else ''}"


def items(seed=7):
    """Every item the teacher is asked to write requests for."""
    rng = random.Random(seed)
    out = []

    def add(key, kind, group, answer, desc, vocab="", rounds=6, **extra):
        out.append({"key": key, "kind": kind, "group": group, "answer": answer, "desc": desc, "vocab": vocab, "rounds": rounds, **extra})

    for argv, group, desc, vocab in FIXED:
        add("cmd." + ".".join(argv), "cmd", group, wire.render(wire.cmd(*argv)), desc, vocab, rounds=7, plain=3)

    # The bar has only a plain toggle, so show and hide share its answer.
    for key, desc in (("on", "Show the bar."), ("off", "Hide the bar.")):
        add(f"cmd.toggle.bar.{key}", "cmd", "bar", wire.render(wire.cmd("toggle", "bar")), desc, V_BAR, rounds=7, plain=3)

    for theme in THEMES:
        add(f"theme.{theme}", "cmd", "theme", wire.render(wire.cmd("theme", "set", theme)), f'Switch the desktop theme to "{theme}".',
            "The user may type the theme name in lowercase, run together, shortened or slightly misspelled, but it must still clearly be this theme.",
            rounds=4 if theme in STOCK_THEMES else 3, theme=theme)
    for font in FONTS:
        add(f"font.{font}", "cmd", "font", wire.render(wire.cmd("font", "set", font)), f'Set the system font (the monospace font used in the terminal and UI) to "{font}".',
            "The user may type the font name in lowercase, shortened (without Nerd Font or Mono) or slightly misspelled, but it must still clearly be this font.",
            rounds=3, font=font)

    special = {100: "the maximum (100 percent)", 1: "the minimum (1 percent)", 50: "50 percent (half)"}
    for level in sorted(set(list(range(5, 101, 5)) + [1, 33, 42, 66, 72, 88])):
        add(f"brightness.{level}", "cmd", "screen", wire.render(wire.cmd("brightness", "display", f"{level}%")),
            f"Set the screen brightness to {special.get(level, f'{level} percent')}.", "", rounds=3 if level % 10 == 0 else 2, plain=1, number=level)
    for size in range(9, 21):
        add(f"text.{size}", "cmd", "text", wire.render(wire.cmd("display", "text", "size", size)), f"Set the text size to {size}.",
            "People say text size or font size. The number must appear.", rounds=3, plain=1, number=size)

    delays = [1, 2, 3, 5, 5, 10, 10, 10, 15, 15, 20, 20, 25, 30, 30, 30, 40, 45, 45, 50, 60, 60, 60, 75, 90, 90, 120, 120, 180, 240, 300, 480]
    for i in range(170):
        minutes = rng.choice(delays)
        if i % 5 == 0:
            add(f"reminder.{i}", "cmd", "reminder", wire.render(wire.cmd("reminder", minutes)),
                f"Set a reminder for {minutes_text(minutes)} from now, with no message.",
                "The delay may be given in minutes or hours. The request must not say what the reminder is about.", rounds=1, number=minutes)
        else:
            task = rng.choice(TASKS)
            add(f"reminder.{i}", "cmd", "reminder", None, f'Set a reminder for {minutes_text(minutes)} from now, about: "{task}".',
                f'The delay may be given in minutes or hours. Every request must contain the exact words "{task}".', rounds=1,
                number=minutes, reminder=[minutes, task], must=[task])

    targets = (
        [("omarchy", say, value, label, "") for say, value, label in LAUNCHERS] * 5
        + [("menu", say, value, label, "") for say, value, label in MENUS] * 3
        + [("panel", say, value, label, "") for say, value, label in PANELS] * 3
        + [("launch", f"the {name} app", cmd, name, "") for name, cmd in APPS] * 2
        + [("tui", f"{name}, a terminal program", cmd, name, "") for name, cmd in TUIS] * 2
        + [("webapp", f"the {name} website as a web app", url, name, "") for name, url in SITES] * 2
        + [("webapp", f"the web address {url} as a web app", url, name, url) for name, url in PLAIN_URLS] * 2
    )
    for i, (kind, say, value, label, must) in enumerate(targets):
        mods = weighted(rng, MOD_SETS)
        key, spoken = rng.choice(KEYS)
        keys = " + ".join(mods + [key])
        add(f"bind.{i}", "bind", "bind", wire.render(wire.bind(keys, label, kind, value)),
            f"Make a keyboard shortcut: {say_keys(mods, spoken)} opens {say}.", V_SUPER + (f" Every request must contain the exact address {must}." if must else ""),
            rounds=1, keys=[mods, key, spoken], target=[kind, say, value], must=[must] if must else [])

    # A second batch of shortcuts, added later. It has its own random stream so
    # the items above keep their keys. It leans on named keys, function keys
    # and digits, which the first batch has few of.
    rng2 = random.Random(seed + 1)
    special_keys = NAMED_KEYS * 3 + [(f"F{n}", f"F{n}") for n in range(1, 13)] + [(c, c) for c in "0123456789"]
    one_of_each = (
        [("omarchy", say, value, label) for say, value, label in LAUNCHERS]
        + [("menu", say, value, label) for say, value, label in MENUS]
        + [("panel", say, value, label) for say, value, label in PANELS]
        + [("launch", f"the {name} app", cmd, name) for name, cmd in APPS]
        + [("tui", f"{name}, a terminal program", cmd, name) for name, cmd in TUIS]
        + [("webapp", f"the {name} website as a web app", url, name) for name, url in SITES]
    )
    for i in range(260):
        kind, say, value, label = rng2.choice(one_of_each)
        mods = weighted(rng2, MOD_SETS)
        key, spoken = rng2.choice(special_keys)
        add(f"bind2.{i}", "bind", "bind", wire.render(wire.bind(" + ".join(mods + [key]), label, kind, value)),
            f"Make a keyboard shortcut: {say_keys(mods, spoken)} opens {say}.", V_SUPER, rounds=1,
            keys=[mods, key, spoken], target=[kind, say, value], must=[])

    for name, (question, desc, topics) in ASK.items():
        for j, topic in enumerate(topics):
            add(f"ask.{name}.{j}", "ask", name, wire.render(wire.ask(question)), desc, f"Base every request on this idea: {topic}.", rounds=2 if len(topics) > 6 else 4, topic=topic)
    for name, (reason, desc, topics) in HANDOFF.items():
        for j, topic in enumerate(topics):
            add(f"handoff.{name}.{j}", "handoff", name, wire.render(wire.handoff(reason)), desc, f"Base every request on this idea: {topic}.", rounds=2 if len(topics) > 20 else 3, topic=topic)
    more.add_items(add, sys.modules[__name__])
    # The binary's grammar only offers the questions and reasons in its own lists.
    for item in out:
        if item["kind"] in ("ask", "handoff"):
            said = wire.parse(item["answer"])[0]
            assert said.get("question") in POLICY["questions"] or said.get("reason") in POLICY["reasons"], item["answer"]
    return out


# ---------------------------------------------------------------- line-ups for the round trip

UNCLEAR = "The request leaves out a detail that is needed, such as which value, which side or which keys."
NONE = "None of these."


def _desc(item):
    return f'{item["desc"]} ({item["topic"]})' if "topic" in item else item["desc"]


_INDEX = {}


def _index(pool):
    if id(pool) not in _INDEX:
        _INDEX[id(pool)] = {p["key"]: p for p in pool}
    return _INDEX[id(pool)]


def lineup(item, pool, rng):
    """The right description among near misses.

    Returns (options, answers). `answers[i]` is the answer option i stands
    for, or None. Picking any option with the item's own answer is a pass, so
    two topics that share a reply do not count against each other.
    """
    wrong = []  # (description, answer or None)
    fixed = [p for p in pool if p["key"].startswith("cmd.")]
    kind = item["kind"]

    def take(others):
        wrong.extend((_desc(p), p["answer"]) for p in others)

    def some(group, n):
        return rng.sample(group, min(n, len(group)))

    if "family" in item:
        peers = [p for p in pool if p.get("family") == item["family"] and p["key"] != item["key"]]
        close = [p for p in peers if p["sib"] == item["sib"]]
        if "tmpl" in item:
            # The same keys doing something else, and other keys doing the same.
            said = item.get("said") or say_keys(item["keys"][0], item["keys"][2])
            if "keys" in item:
                mods, key, spoken = item["keys"]
                _, other_spoken = rng.choice([k for k in KEYS if k[0] != key])
                other_mods = rng.choice([m for m, _ in MOD_SETS if m != mods])
                wrong.append((item["tmpl"].format(keys=say_keys(mods, other_spoken)), None))
                wrong.append((item["tmpl"].format(keys=say_keys(other_mods, spoken)), None))
            for p in some(close, 4) + some(peers, 4):
                wrong.append((p["tmpl"].format(keys=said), item["answer"] if p["act"] == item["act"] else None))
            wrong.append(("Do that right now, one time, with no keyboard shortcut involved.", None))
        else:
            by_key = _index(pool)
            take(by_key[k] for k in item.get("near", ()) if k in by_key)
            take(some([p for p in close if p["group"] == item["group"]], 5))
            take(some(close, 4))
            take(some(peers, 3))
            near = more.NEAR.get(item["sib"], (item["group"],))
            take(some([p for p in fixed if p["group"] in near and p["key"] != item["key"]], 5))
    elif kind == "bind":
        mods, key, spoken = item["keys"]
        _, say, _ = item["target"]
        _, other_spoken = rng.choice([k for k in KEYS if k[0] != key])
        other_mods = rng.choice([m for m, _ in MOD_SETS if m != mods])
        wrong.append((f"Make a keyboard shortcut: {say_keys(mods, other_spoken)} opens {say}.", None))
        wrong.append((f"Make a keyboard shortcut: {say_keys(other_mods, spoken)} opens {say}.", None))
        others = [p for p in pool if "target" in p and p["target"][2] != item["target"][2]]
        for p in rng.sample(others, 4):
            wrong.append((f"Make a keyboard shortcut: {say_keys(mods, spoken)} opens {p['target'][1]}.", None))
        wrong.append(("Open that app or site right now, with no shortcut involved.", None))
    elif "theme" in item or "font" in item:
        field = "theme" if "theme" in item else "font"
        words = set(item[field].lower().split())
        peers = [p for p in pool if field in p and p["key"] != item["key"]]
        take([p for p in peers if words & set(p[field].lower().split())][:4])
        take(rng.sample(peers, 5))
        take(p for p in fixed if p["group"] == field)
    elif "number" in item:
        peers = [p for p in pool if p["group"] == item["group"] and p["key"] != item["key"] and p["kind"] == "cmd"]
        same = [p for p in peers if p["key"].split(".")[0] == item["key"].split(".")[0]]
        take(rng.sample(same, min(5, len(same))))
        take([p for p in peers if p["key"].startswith("cmd.")][:6])
    elif kind == "cmd":
        take(p for p in fixed if p["group"] == item["group"] and p["key"] != item["key"])
        if item["group"] in ("restart", "power", "device"):
            take(p for p in fixed if p["group"] in ("restart", "power", "device") and p["group"] != item["group"])
    else:
        seen = set()
        for p in rng.sample([p for p in pool if p["kind"] in ("ask", "handoff") and p["group"] != item["group"]], 40):
            if p["group"] not in seen and len(seen) < 7:
                seen.add(p["group"])
                wrong.append((p["desc"], p["answer"]))
    right = (_desc(item), item["answer"])
    unique = {}
    for desc, answer in wrong:
        if desc != right[0]:
            unique.setdefault(desc, answer)
    wrong = list(unique.items())[:12]
    for p in rng.sample(fixed, 8):
        if len(wrong) < 13 and _desc(p) not in unique and _desc(p) != right[0]:
            wrong.append((_desc(p), p["answer"]))
    options = wrong + [right]
    rng.shuffle(options)
    if kind != "ask":
        options.append((UNCLEAR, None))
    options.append((NONE, None))
    return [o[0] for o in options], [o[1] for o in options]


# What a request must contain to count as naming a key.
KEY_WORDS = {
    "RETURN": ["enter", "return"], "SPACE": ["space", "spacebar"], "TAB": ["tab"], "ESCAPE": ["esc", "escape"],
    "BACKSPACE": ["backspace"], "DELETE": ["delete", "del"], "HOME": ["home"], "END": ["end"], "COMMA": ["comma", ","],
    "PERIOD": ["period", "dot", "."], "SLASH": ["slash", "/"], "SEMICOLON": ["semicolon", ";"],
    "MINUS": ["minus", "dash", "hyphen", "-"], "EQUAL": ["equal", "equals", "="], "LEFT": ["left"], "RIGHT": ["right"],
    "UP": ["up"], "DOWN": ["down"], "PAGEUP": ["pageup", "pgup", "page up", "page-up"], "PAGEDOWN": ["pagedown", "pgdn", "pgdown", "page down", "page-down"],
    "INSERT": ["insert", "ins"], "MENU": ["menu"], "PRINT": ["print", "prtsc", "prtscn", "printscreen"],
}
MOD_SPELLINGS = {"SUPER": ["super", "win", "windows", "meta", "mod"], "SHIFT": ["shift"], "CTRL": ["ctrl", "control"], "ALT": ["alt"]}


# A key that is also a word or a mark of any sentence, such as "a" or ".", is
# only named where a key can be. That is next to a modifier, or as "the a key".
_MOD = "(?:" + "|".join(word for words in MOD_SPELLINGS.values() for word in words) + ")"
_OPEN, _CLOSE = r"[\"'`(\[<]?", r"[\"'`)\]>]?"
_PRESS = r"(?:(?:while|then|press|pressing|hit|hitting|tap|tapping|the|letter)\s+)*"
# "super a", "super + a", "super key + a", "super and then press a", "<super>a"
AFTER_MOD = re.compile(
    rf"(?<![a-z0-9]){_MOD}(?:\s+{_PRESS}|>\s*"
    rf"|(?:\s+key)?{_CLOSE}(?:\s*[+&/-]\s*|,?\s+(?:and|plus|then|followed\s+by|together\s+with)\s+|,\s+(?=press|hit|tap))(?:key\s+)?{_PRESS}(?:key\s+)?){_OPEN}$"
)
# "win key a opens files", but not "make the super key a launcher"
AFTER_MOD_KEY = re.compile(rf"(?<![a-z0-9]){_MOD}\s+key\s+{_OPEN}$")
KEY_ENDS = re.compile(rf"{_CLOSE}(?:\s*$|[,;:.!?](?:\s|$)|\s+(?:opens?|launch(?:es)?|starts?|runs?|shows?|toggles?|does|goes|brings|is|should|must|to|for|as|=|->)(?![\w-]))")
# "a + super", "a with super", "press a while holding super"
BEFORE_MOD = re.compile(rf"{_CLOSE}(?:\s*[+&/-]\s*|\s+(?:and|plus|with|while)\s+)(?:(?:hold|holding|press|pressing|down|the)\s+)*{_OPEN}{_MOD}(?![a-z0-9])")


def _spots(lower, key):
    """Where a lowercase request names a key."""
    for word in KEY_WORDS.get(key, [key.lower()]):
        for found in re.finditer(r"(?<![a-z0-9])" + re.escape(word) + r"(?![a-z0-9])", lower):
            before, after = lower[: found.start()], lower[found.end() :]
            if (
                word not in ("a", "i") and word[0].isalnum()
                or AFTER_MOD.search(before)
                or AFTER_MOD_KEY.search(before) and KEY_ENDS.match(after)
                # A mark that ends a word belongs to the sentence.
                or re.search(rf"(?:^|\s){_OPEN}$", before) and BEFORE_MOD.match(after)
                or re.search(rf"\bthe\s+{_OPEN}$", before) and re.match(rf"{_CLOSE}\s+key\b", after)
            ):
                yield found.start()


def names_keys(request, mods, key):
    """True if the request spells out every modifier and the key."""
    lower = request.lower()
    tokens = set(re.findall(r"[a-z0-9]+", lower))
    for mod, spellings in MOD_SPELLINGS.items():
        if (mod in mods) != bool(tokens & set(spellings)):
            return False
    return any(True for _ in _spots(lower, key))


def names_chord(request, chord):
    """True if the request spells out the key and every modifier of `chord`. Other keys may be named too."""
    lower = request.lower()
    tokens = set(re.findall(r"[a-z0-9]+", lower))
    *mods, key = chord.split(" + ")
    if not all(tokens & set(MOD_SPELLINGS[mod]) for mod in mods):
        return False
    return any(True for _ in _spots(lower, key))


def keys_named(request, item):
    """A request for a keybinding has to say which keys."""
    if "keys" in item:
        return names_keys(request, item["keys"][0], item["keys"][1])
    if "chords" in item:
        source, target = item["chords"]
        if not names_chord(request, source):
            return False
        # "remap X to Y" makes X press Y. A request that names Y's key first has them the other way round.
        at = [_key_at(request.lower(), chord.split(" + ")[-1]) for chord in (source, target)]
        return not (0 <= at[1] < at[0])
    return True


def _key_at(lower, key):
    """Where a key is first named in a lowercase request, or -1."""
    return min(_spots(lower, key), default=-1)


# ---------------------------------------------------------------- lists shown in the prompt

def _shares_word(a, b):
    return bool(set(a.lower().split()) & set(b.lower().split()))


def sample_names(rng, stock, extra, need=None, without=None):
    """A list a real machine might report. `need` is always in it, and nothing like `without` is."""
    roll = rng.random()
    if roll < 0.5:
        names = list(stock)
    elif roll < 0.8:
        names = list(stock) + rng.sample(extra, rng.randint(1, 8))
    else:
        names = rng.sample(stock + extra, rng.randint(3, 22))
    if need and need not in names:
        names.append(need)
    if without:
        names = [n for n in names if not _shares_word(n, without)]
    return sorted(set(names), key=str.lower)


def sample_lists(rng, theme=None, font=None, no_theme=None, no_font=None):
    return (sample_names(rng, STOCK_THEMES, EXTRA_THEMES, theme, no_theme),
            sample_names(rng, STOCK_FONTS, EXTRA_FONTS, font, no_font))


if __name__ == "__main__":
    everything = items()
    by_kind = {}
    for it in everything:
        by_kind.setdefault(it.get("family") or it["key"].split(".")[0], []).append(it)
    for kind, group in by_kind.items():
        print(f"{kind:10} {len(group):5} items  {sum(i['rounds'] for i in group):5} calls")
    print(f"{'total':10} {len(everything):5} items  {sum(i['rounds'] for i in everything):5} calls")
    rng = random.Random(1)
    for it in rng.sample(everything, 4) + [rng.choice(group) for name, group in by_kind.items() if name in sys.argv[1:]]:
        options, answers = lineup(it, everything, rng)
        print("\n" + it["key"], it["answer"])
        for option, answer in zip(options, answers):
            print(" *" if answer == it["answer"] and answer else "  ", option)
    assert names_keys("win+shift e opens obsidian", ["SUPER", "SHIFT"], "E")
    assert not names_keys("monkeytype webapp hotkey", ["SUPER"], "X")
    assert names_keys("bind super + . to emojis", ["SUPER"], "PERIOD")
    assert not names_keys("open emoji picker with super+shift+b", ["SUPER"], "B")
    # "a", "i" and the marks of a sentence name a key only where a key can be.
    for key, texts in {
        "A": ["super a opens files", "super+a files", "win-a files", "super and a opens files", "hold super and press a for files", "the a key with super opens files", "super+'a' files"],
        "I": ["super i files", "SUPER+I FILES", "windows key and i opens files", "i want super+i to open files"],
        "COMMA": ["super+, opens files", "super , opens files", "super comma, please"],
        "PERIOD": ["super+.", "super dot files", 'super + "." files'],
        "SLASH": ["super+/ opens files"],
        "SEMICOLON": ["super+; files"],
        "MINUS": ["super+- files", "super - files", "super-- files", "super minus files"],
        "EQUAL": ["super+= files"],
    }.items():
        for text in texts:
            assert names_keys(text, ["SUPER"], key), (key, text)
    for key, texts in {
        "A": ["make super open a file manager", "a shortcut with super for files", "make the super key a launcher"],
        "I": ["i want super to open files", "can i use super for files", "with super, i want files"],
        "COMMA": ["super, please, opens files", "super+b, please"],
        "PERIOD": ["open files with super."],
        "SLASH": ["super opens the read/write notes"],
        "SEMICOLON": ["use super; open files"],
        "MINUS": ["win-e opens files", "open file-manager with super"],
        "EQUAL": ["super+e = files"],
    }.items():
        for text in texts:
            assert not names_keys(text, ["SUPER"], key), (key, text)
    # Every way to join a modifier and a key, with every key that is also a word or a mark.
    for key, sign in {"A": "a", "I": "i", "COMMA": ",", "PERIOD": ".", "SLASH": "/", "SEMICOLON": ";", "MINUS": "-", "EQUAL": "="}.items():
        for mod in ("super", "win", "Windows", "META"):
            for way in (
                "{m} {k}", "{m}+{k}", "{m} + {k}", "{m} key + {k}", "{m} key+{k}", "{m} key and {k}", "{m} key {k}", "{m} + key {k}", "{m} & {k}", "{m} and {k}", "{m} plus {k}",
                "<{m}>{k}", "{m}+[{k}]", "[{m}]+[{k}]", "'{m}' + '{k}'", '"{m}"+"{k}"', "hold {m}, then {k}", "hold {m}, press {k}", "hold {m} and then press {k}", "hold {m} while pressing {k}", "{m} followed by {k}",
                "{k} + {m}", "{k} with {m}", "{k} and {m}", "press {k} while holding {m}", "press {k} while holding down the {m} key",
            ):
                for text in ("{} opens files", "bind {} to files", "files on {}", "open files with {}, please"):
                    text = text.format(way.format(m=mod, k=sign))
                    assert names_keys(text, ["SUPER"], key), (key, text)
    for text in ("super/a opens files", "super-a opens files", "ctrl+a, or super then a,"):
        assert names_keys(text, ["CTRL", "SUPER"] if "ctrl" in text else ["SUPER"], "A"), text
    for text in (
        "make super key a launcher", "use the super key a to-do list opens with", "give me a super shortcut for files", "a key with super for files", "with super, a file manager",
        "open a terminal with super", "i need files with super", "bind super+b to a browser",
    ):
        assert not names_keys(text, ["SUPER"], "A") and not names_keys(text, ["SUPER"], "I"), text
    for text in ("open files, and super", "open files. super+b", "files; with super+b", "files, with super+b", "read/write notes with super+b"):
        for key in ("COMMA", "PERIOD", "SEMICOLON", "SLASH"):
            assert not names_keys(text, ["SUPER"], key), (key, text)
    for item in everything:
        assert keys_named(item["desc"], item), item["desc"]
    select_all = {"chords": ["CTRL + Z", "CTRL + A"]}
    for text in ("set up a remap so ctrl+z selects all", "i want a key: ctrl+z should press ctrl+a", "a remap please, ctrl z to ctrl a"):
        assert keys_named(text, select_all), text
    assert keys_named("remap ctrl key + z to ctrl key + a", select_all)
    assert not keys_named("remap ctrl key + a to ctrl key + z", select_all)
    assert not keys_named("remap ctrl+a to ctrl+z", select_all)
