"""What the cards answer in another form than the labels in the test files, and what they answer better."""

# A switch by the words the model writes, the words that say which way, and
# what each of the two desktops would be turned to. Desktop `a` is quiet about
# nothing: the sound, the bar and the gaps are there. On `b` it is all the
# other way.
SWITCHES = [
    ("audio output volume mute-toggle", "audio output muted", "on", "off"),
    ("audio input mute", "audio input muted", "on", "off"),
    ("toggle nightlight", "toggle nightlight", "on", "off"),
    ("toggle notification silencing", "toggle notification silencing", "on", "off"),
    ("toggle screensaver", "toggle screensaver", "off", "on"),
    ("toggle suspend", "toggle suspend", "off", "on"),
    ("toggle bar", "toggle bar", "hidden", "shown"),
    ("hyprland window gaps toggle", "hyprland window gaps", "off", "on"),
    ("hyprland window single square aspect toggle", "hyprland window single square aspect", "on", "off"),
]

# A request, the card that is right, and why the label is not. Say what the card
# does that the label could not, such as opening an app. One that no longer
# differs from its label has to go, unless this binary does not have the card.
RIGHT = {
    "remind me at 5pm to leave": (None, "the label is from before Makase knew what time it is"),
    "remuind me at 5pm to leave": (None, "the same"),
    "turn off wifi": ("net.wifi_off", "the label is from before Makase could turn Wi-Fi off"),
    "set refresh rate to 120hz": ("panel.screen", "the card opens the panel, and the box says that the number is not in the plan"),
    "set the resolution to 4k": ("panel.screen", "the same"),
    "set the resoltion to 4k": ("panel.screen", "the same"),
    "set refredh rate to 120hz": ("panel.screen", "the same"),
    "font size 40": ("text.set", "the card says the range, and the label asks for a size"),
    "text size 30": ("text.set", "the same"),
    "dark mode": ("theme.dark", "the card picks a theme, or says that this one is dark already"),
}
DOCK = "the card has the way of Omarchy 4.6, which shows a dock in more ways than the label knows"
STEP = "the label asks for a size, and the card takes one step"
PICK = "the label asks which theme, and the card opens the list of them or picks one"
OPEN = "the label is from before Makase could open things"
FACT = "the label is from before Makase could answer it"
SCREEN = "the label is from before Makase could set the screen"
MENU = "the label asks which one, and the card opens the menu where the user picks it"
EDIT = "the label opens a menu, and the card the file itself"
MANY = "the model was taught a limit of three, and a list may have eight now"
for card, why, requests in [
    ("dock.hide", DOCK, ["auto hide the dock", "make the dock auto-hide", "the dock should hide itself"]),
    ("dock.show", DOCK, ["stop hiding the dock", "keep the dock visible all the time", "stop hidng the dock"]),
    ("text.bigger", STEP, ["bigger text", "text bigger", "make text bigger", "biggger text", "text buigger", "make text bifger"]),
    ("text.smaller", STEP, ["smaller text", "smalleer text"]),
    ("theme.pick", PICK, ["change the theme", "switch themes", "chanfe the theme"]),
    ("theme.any", PICK, ["pick a new theme"]),
    ("open.app", OPEN, ["open firefox", "launch spotify", "start discord", "open spotify", "open slack", "start discotrd", "open slaxk"]),
    ("open.app", OPEN, ["open spotfy", "open fireefox", "launch spotift"]),
    ("close.app", "the label is from before Makase could close an app", ["kill chrome"]),
    ("open.site", OPEN, ["open youtube", "open youtue"]),
    ("open.address", OPEN, ["go to github.com", "go to githyb.com"]),
    ("open.terminal", OPEN, ["open the terminal", "open the terminl"]),
    ("open.browser", OPEN, ["launch the browser", "launch the brlowser"]),
    ("ask.disk", FACT, ["show disk usage", "how much disk space is free", "how much disk spce is free", "show disk usafge"]),
    ("ask.sum", FACT, ["what's 17 times 23"]),
    ("screen.size", SCREEN, ["set resolution to 2560x1440", "set the screen resolution to 1920x1080", "set the resolution to 4k"]),
    ("screen.size", SCREEN, ["set the screen reslution to 1920x1080", "set the resoltion to 4k", "set resllution to 2560x1440"]),
    ("screen.rate", SCREEN, ["set refresh rate to 120hz", "set refredh rate to 120hz"]),
    ("open.part", MENU, ["change default browser", "chsange default browser", "set my default browser", "set my default broswser"]),
    ("open.part", MENU, ["pick another default editor", "pick anoher default editor", "switch default terminal", "switch default termknal"]),
    ("open.config", EDIT, ["edit my hyprland config"]),
    (None, SCREEN, ["rotate the screen", "rotate my monitor"]),
    (None, MANY, ["mute, lock, hide the bar and turn on the night light", "louder, dimmer, lock, and hide the bar", "louder, dimker, lock, and hide the bar"]),
]:
    RIGHT.update({request: (card, why) for request in requests})

# The cards that pick at random. Two runs may differ there and both be right.
RANDOM = {"theme.any"}


def at_random(request, *replies):
    """True for a request of such a card, where the cards gave each of these lines of `makase eval`."""
    return RIGHT.get(request, ("", ""))[0] in RANDOM and all(reply.get("by") == "cards" for reply in replies)


# What a card says for a switch, and what the label has for it.
TOGGLES = {f"{base} {way}": toggle.split(" ") for toggle, base, *ways in SWITCHES for way in ways}


def toggled(action):
    """The command as the labels have it."""
    if action["type"] == "do" and action["card"].startswith("default."):
        return {"type": "cmd", "argv": ["default", action["card"].removeprefix("default."), *action["with"]]}
    if action["type"] == "cmd":
        return dict(action, argv=TOGGLES.get(" ".join(action["argv"]), action["argv"]))
    return action
