# Makase

Press a key, type what you want changed on your Omarchy desktop, press Enter.

![The Makase text box on an Omarchy desktop](preview.png)

```
move the bar to the bottom
tokyo night
increase the mouse speed by 50%
change the background to sunset.jpg
move this window to workspace 3
open firefox
pause the music
do not disturb for an hour
what's the wifi password
super shift y opens youtube
remind me in 10 min to call mom
```

Makase reads most everyday requests by itself, and a 64 MB model on your CPU reads the rest. The model can only pick from an allowlist of Omarchy commands, menu entries and settings. Nothing you type is sent anywhere, except when you ask for a web search. That opens in your browser. If you ask for the weather, Omarchy's own command gets it from wttr.in.

This repository is the installable plugin. The source, the tests and the training code are at [itsthecsguy/makase](https://github.com/itsthecsguy/makase).

## Install

```
omarchy plugin add https://github.com/itsthecsguy/omarchy-makase --enable
```

That is the whole install. Once the plugin is enabled it does three things on its own, all inside your home folder:

1. Binds `SUPER + CTRL + M` to open the box. If that key already does something, Makase leaves it alone and sends a notification that says how to pick another.
2. Downloads the model, 64 MB, from [Hugging Face](https://huggingface.co/thecsguy/makase-v2-GGUF) to `~/.local/share/makase/makase.gguf` and checks its SHA-256. Open the box while it downloads and you see the progress. A download that was cut off resumes.
3. Links `~/.local/bin/makase` to `bin/makase` in this folder, so `makase` works in a terminal. A file or a link to another program already at that path is left alone.

To use another key:

```
makase setup --key "SUPER + Y"
```

The box moves to the new key. Add `--replace` to take a key that already does something, such as `SUPER + M`, which minimizes a window on a stock Omarchy.

## Use

Press `SUPER + CTRL + M` and type a request. Makase shows what it is about to do while you type. Press Enter to do it, or Esc to cancel. A clear request takes one Enter when undo can reverse it or nothing is lost by it, and you can press it before the plan is there. A keybinding, a shutdown, closing a window, emptying the trash and any other change Makase flags takes a second Enter. A new size, rate or rotation of the screen goes back after 15 seconds unless you press Enter once more to keep it. Type `undo` to reverse the last change.

Under the plan are up to three other things you may have meant. Down and Enter pick one, or a click.

A request that starts with a slash is a command, and needs no model. `/themes`, `/fonts` and `/settings` list what there is to choose from on your machine. `/theme <name>` and `/font <name>` switch to one, with the same plan and the same Enter as any other request. `/undo` reverses the last change, and `/help` lists them all. `/misses on` keeps a list of the requests that came to nothing, on your computer alone. It is off until you type that.

One request can hold up to eight changes, such as "tokyo night, gaps 12 and bar at the top". If a detail is missing, Makase asks for it, and the next thing you type can be the answer. After a change you can go on from it with "a bit more" or "turn it off".

You can also ask "is Bluetooth on", "how do I take a screenshot", "how much disk space is left", "what's the weather", "what time is it in Tokyo" or "what is 15% of 80". The Wi-Fi password and the last notification show only after Enter. When Makase is not sure what you meant, it says so above the plan and takes a second Enter. What it cannot do it says, and often it lists where to look: a key, a menu or a page of the Omarchy manual.

It can control the window you are in, go to workspaces, open and close apps, sites and folders, and work your music player. It can change themes, fonts, backgrounds, the bar and the dock, gaps and borders, pointer and keyboard settings, volume and brightness, the resolution and rotation of the screen, where the sound comes out, keybindings, apps that start at login, and anything in the Omarchy menu. It can turn on do not disturb for a while, shut down later, set a reminder, turn on airplane mode and empty the trash. [The main README](https://github.com/itsthecsguy/makase#what-you-can-ask) has examples for each, and says what Makase does not do. `makase policy` and `makase cards` print the full lists. A row can also be a key or a menu entry of your own, which is in neither. If you pick one, the plan shows its whole command and takes two Enters.

`makase doctor` checks the machine and prints one line per finding. Run it first if something fails.

## What you need

- Omarchy 4.5 or newer.
- An x86-64 CPU with AVX2, which covers Intel since 2013 and AMD since 2015, or a 64-bit ARM CPU.
- `curl` and `sha256sum`, which Omarchy ships with.
- `git`, which `omarchy plugin add` already used to fetch this folder.
- 64 MB of disk for the model.

## What is in this folder

| File | What it is |
|---|---|
| `ui-<hash>/Makase.qml` | The text box |
| `ui-<hash>/Service.qml` | Runs `makase setup --auto` when the plugin loads: the key, the model, the daily look for a newer release, and one run of the model so the first request is fast |
| `ui-<hash>/Kept.qml` | The empty window that stays open for the text box, so it opens faster |
| `bin/makase` | A 30-line sh script that starts the binary for this machine's processor |
| `bin/x86_64/makase`, `bin/aarch64/makase` | The program that does the work, one build for each processor type, built from [the source](https://github.com/itsthecsguy/makase) by its release workflow |
| `i18n/en.json` | The strings |

The folder name carries a hash of the three QML files. A release that changes them publishes a new folder, which the running shell loads without a restart.

The commit message of each release names the source tag and the SHA-256 of both binaries. The same files are attached to that tag's [release](https://github.com/itsthecsguy/makase/releases) as `makase-x86_64-linux` and `makase-aarch64-linux`, so you can compare them.

```
sha256sum ~/.config/omarchy/plugins/io.github.itsthecsguy.makase/bin/*/makase
```

To run your own build instead, clone the source and run its `install.sh`.

## Update

```
omarchy plugin update io.github.itsthecsguy.makase
```

The running shell loads the new text box on its own. Releases up to 0.3.0 needed `omarchy restart shell` after an update, and 0.3.1 ended that. When an update expects a newer model, Makase downloads it in the background, and the model you have keeps answering until the new one is there.

`omarchy update` does not update plugins, so Makase tells you itself. Once a day it reads the release tags of this repository with `git ls-remote` and sends one notification when a newer release is out. `makase updates` shows what it knows and `makase updates off` stops the daily look.

## If the text box looks wrong

An empty, see-through window stays open so that the box comes up faster. If the box or a fullscreen game misbehaves, turn that window off. The box then makes a new one at each opening and comes up a little later.

```
touch ~/.local/state/makase/no-kept-window
omarchy restart shell
```

Delete the file and restart the shell to turn it on again.

## What it sends and stores

- Your requests stay on the machine. Only the words of a web search you ask for go out, to Google or YouTube in your browser. The text box hands each request to the binary on standard input.
- Nothing stores a request unless you turn on the list of failed requests with `/misses on`. It holds at most 200 of them for 30 days, leaves out what looks private, and is never sent anywhere. `/misses clear` deletes it.
- The weather, when you ask for it, comes from wttr.in through Omarchy's own command. If Omarchy's settings have no place, that command first asks geo.omarchy.org where the computer is.
- Two other things use the network: the model download from Hugging Face, checked against a SHA-256 in the binary, and the daily `git ls-remote` on this repository. Neither sends anything about you or your requests.
- `~/.local/state/makase` holds the undo history with what each change did, that list, the plan waiting for Enter, a note about do not disturb or airplane mode while Makase has one of them on, a copy of Omarchy's command, theme and font lists, and the model's saved reading of the fixed part of the prompt. Only you can read it.

## Remove

```
makase setup --remove
omarchy plugin remove io.github.itsthecsguy.makase
```

The first command takes out the key, the model, the `makase` link, the undo history and the list of failed requests. It also calls off a shutdown that Makase has set, and ends a do not disturb that has a timer. The second removes this folder.

## License

MIT for the code and Apache 2.0 for the model weights, like the [SmolLM2-135M](https://huggingface.co/HuggingFaceTB/SmolLM2-135M) base they were trained from. The model of 0.3.0 came under a license with a revenue limit on commercial use, and 0.3.1 replaced it.
