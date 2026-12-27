<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="media/makase-logo-dark.png">
    <img src="media/makase-logo-light.png" alt="Makase" width="380">
  </picture>
</p>

<p align="center">Press a key, type what you want changed on your Omarchy desktop, press Enter.</p>

<p align="center">
  <a href="https://github.com/itsthecsguy/makase/actions/workflows/ci.yml"><img src="https://github.com/itsthecsguy/makase/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/itsthecsguy/makase/releases/latest"><img src="https://img.shields.io/github/v/release/itsthecsguy/makase" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT license"></a>
  <a href="https://huggingface.co/thecsguy/makase-v2-GGUF"><img src="https://img.shields.io/badge/model-64%20MB-orange" alt="Model, 64 MB"></a>
</p>

![Makase on an Omarchy laptop: the bar moves to the bottom, the theme changes to Tokyo Night, and undo puts the theme back](media/makase-demo.gif)

That is a screen recording from an Omarchy 4.5 laptop, with two pauses trimmed. The [49 second launch video](media/makase-launch.mp4) is an animated mock-up with sound.

```
move the bar to the bottom
tokyo night
increase the mouse speed by 50%
change the background to sunset.jpg
let ctrl-a go to beginning of line and ctrl-e go to end of line
super shift y opens youtube
remind me in 10 min to call mom
```

A 64 MB model runs on your CPU, inside the `makase` binary. Your requests never leave the machine. The model can only pick from an allowlist of 62 `omarchy` commands, 214 Omarchy menu entries and 61 settings, and Makase shows a plan before it changes anything.

"Makase" is Japanese for "leave it to me". Omarchy takes its name from omakase, the same word with an honorific.

## Install

```
omarchy plugin add https://github.com/itsthecsguy/omarchy-makase --enable
```

That is the whole install. You need Omarchy 4.5 or newer on an x86-64 CPU with AVX2, which covers Intel since 2013 and AMD since 2015, or on a 64-bit ARM CPU.

Once enabled, the plugin sets itself up without sudo:

1. **The key.** It binds `SUPER + CTRL + M` to open the box. If that key already does something, Makase leaves it alone and sends a notification that says how to pick another.
2. **The model.** It downloads 64 MB from [Hugging Face](https://huggingface.co/thecsguy/makase-v2-GGUF) to `~/.local/share/makase/makase.gguf` and checks the SHA-256. Open the box while it downloads and you see the progress. A download that was cut off resumes.
3. **The command.** It links `~/.local/bin/makase` to the `makase` command in the plugin folder, so `makase` works in a terminal. A file or a link to another program already at that path is left alone.
4. **The app launcher.** It writes `~/.local/share/applications/makase.desktop` and `~/.local/share/icons/hicolor/scalable/apps/makase.svg` (under `$XDG_DATA_HOME` when that is set), so Makase appears in `Super + Space` → Apps and the `Super + Alt + Space` app grid. A file already at either path without Makase's ownership marker is left alone. To take ownership of the desktop entry, remove its `X-Makase-Managed=true` line; to take ownership of the icon, replace it without the `<desc>` marker.

[omarchy-makase](https://github.com/itsthecsguy/omarchy-makase) is the plugin folder on its own: three QML files, the strings, the launcher entry and icon, and the release binary. Each release there names the tag it was built from and the binary's SHA-256.

| Command | What it does |
|---|---|
| `makase setup --key "SUPER + Y"` | Open the box with another key |
| `makase setup --key "SUPER + M" --replace` | Take a key that already does something. `SUPER + M` minimizes a window on a stock Omarchy |
| `makase setup` | Run the setup again, with a progress bar in the terminal |
| `makase doctor` | Check the machine and print one line per finding |
| `makase updates` | Say whether a newer release is out. Makase looks once a day and sends one notification per release. `makase updates off` stops that |
| `omarchy plugin update io.github.itsthecsguy.makase` | Update. A newer model downloads in the background, and the one you have keeps answering until it is there. The running shell picks up the new text box on its own |

## Use

Press `SUPER + CTRL + M` and type a request. Makase shows what it is about to do while you type. Press Enter to apply it, or Esc to cancel. A keybinding, a shutdown and any other change Makase flags takes a second Enter, and holding the key down does not count as one. Type `undo` to reverse the last change. The box closes by itself before a screenshot, a menu or the lock screen, so it is not in the way.

A request that starts with a slash is a command, and needs no model. `/themes`, `/fonts` and `/settings` list what there is to choose from on your machine. `/theme <name>` and `/font <name>` switch to one, with the same plan and the same Enter as any other request. `/undo` reverses the last change, and `/help` lists them all.

One request can hold up to eight changes, such as "tokyo night, gaps 12 and bar at the top". If a detail is missing, Makase asks for it. After a change you can go on from it with "a bit more", "no, left" or "turn it off".

You can also ask. "Is Bluetooth on" and "what theme is this" are answered from your desktop as it is now, and "how do I take a screenshot" with the key.

A small model writes the nearest thing it knows, also when that is not what you meant. When it is not sure, the box says so above the plan and takes a second Enter. If the request is outside what Makase does, it says so, changes nothing, and lists where to look: a key, a menu or a page of the Omarchy manual. Down and Enter open one.

It also works from a terminal.

```
makase ask "make the window borders 4 pixels wide"   # prints a plan with an id
makase apply <id>
makase undo
```

## What it can change

- Themes, fonts, backgrounds, the bar and the dock.
- Gaps, borders, corners, opacity, blur and shadows.
- Pointer speed, scrolling, the touchpad, key repeat, keyboard layouts and Caps Lock.
- Volume, brightness, night light, Bluetooth, Wi-Fi and power profiles.
- Keybindings that open an app, a web app or a menu, press another key, or run a window action. It can also remove one.
- Apps that start at login, reminders, default apps, screenshots, and lock, restart and shut down.
- Anything in the Omarchy menu, such as installing a listed app or updating the system. Makase opens the entry and Omarchy's own flow takes over.

`makase policy` prints the full list.

## How it stays safe

- The model never writes a shell command. It decodes under a grammar built from the allowlist, so a reply outside the list cannot be produced.
- The binary checks every reply again before it shows a plan, and runs commands as argument lists with no shell.
- Nothing changes until you press Enter on the plan. The plan is flagged when it touches something you rely on, such as Bluetooth, a default app or shutting down.
- `undo` reverses the last change, and Makase says so when a change has no automatic undo.
- Your request goes to the binary on standard input and is not stored. The undo history and the plan waiting for Enter are readable by you alone.
- If the desktop changes between the plan and Enter, such as the key getting bound by something else, Makase shows the plan as it stands now and waits for another Enter.
- The binary has no network code. It runs `curl` to fetch the model, pinned to one revision and one SHA-256, and loads no file that fails that check. Once a day it runs `git ls-remote` on the plugin's own repository to see whether a newer release is out. That sends nothing about you or your requests, and `makase updates off` stops it.

[docs/design.md](docs/design.md) has the full rules.

## Remove

```
makase setup --remove
omarchy plugin remove io.github.itsthecsguy.makase
```

The first command takes out the key, the model, the `makase` link, the launcher entry and icon, and the undo history. The launcher files are removed only while they still carry Makase's marker; a file without it, or a link, is left alone. Run the first command before the second: once the plugin folder is gone, the binary that removes them is gone too. The second command removes the plugin folder.

## Build it yourself

```
git clone https://github.com/itsthecsguy/makase
cd makase
cargo test          # no model needed
./install.sh        # builds with the model runtime and installs that build
```

`install.sh` needs `sudo pacman -S --needed rust cmake base-devel git` and takes a few minutes. It fetches llama.cpp at the commit in `llama.commit`, builds a CPU-only binary of about 9 MB, and installs it the same way the plugin does. `./install.sh --uninstall` removes it.

## Status

Version 0.6.0. Early, and tested as far as one person can test it.

- **0.6.0 has not run on a laptop yet**, and no computer with a graphics chip has shown its new window. It ran on Omarchy 4.6.3 in a virtual machine, where a script opened the box with its key, typed into it, applied changes and undid them. [The design notes](docs/design.md#060-on-omarchy-463-in-a-virtual-machine) list what it did there.
- 0.5.1 has a tag and never went out as an update, so an installed 0.5.0 goes straight to 0.6.0. A test build of 0.5.1 ran on a laptop with Omarchy 4.6.1, where a script typed into the box.
- Install, the model download, plans, apply, undo and remove ran on that laptop with older releases, on Omarchy 4.5.0. So did every update from 0.2.1 to 0.3.2. The updates from 0.3.2 to 0.4.3 and from there to 0.4.4 ran there on 4.6.1.
- No person has typed into a 0.5 or 0.6 box on a computer of their own yet.

0.4.2 adds a first try at [Omarchy A](https://github.com/OrchardLinux/omarchy-a), the port of Omarchy to Apple tablets and phones, written by Tom Ballard. It has run against a stand-in for that port and never on a device. [The design notes](docs/design.md#omarchy-a) say what it needs from the port.

- On 150 requests from Omarchy's public discussions, sealed until the work was done, 0.5.0 showed a wrong plan and no sign of doubt for 12, where 0.4.4 did for 103. Most of them ask for things Makase cannot do.
- Makase gets all 840 requests built on app names the model never saw in training right. Across the five hand-written tests it misses 3 to 5 of 752, depending on the processor. [The model card](https://huggingface.co/thecsguy/makase-v2-GGUF) has every score and the known misses.
- In the virtual machine, on an Intel server, the whole box was on screen 91 ms after the key and took letters after 56 ms. The plan for one change was there 67 ms after the last key at a key every 180 ms, and 140 ms after it at a key every 80 ms. These are medians.
- On a 2021 laptop with an i7-1185G7 the plan of 0.5.1 came about 150 ms after the last key, 100 of which were a wait that is mostly gone now. 0.6.0 has not been timed there.
- An empty window stays open so that the box can open fast. It takes about 55 MB of memory on a 1280 by 800 screen. `touch ~/.local/state/makase/no-kept-window` and `omarchy restart shell` turn it off.
- The model's most common miss is binding a key to something it has never heard of. A site it does not know comes back as an app. A program it does not know is taken for a window app unless you say terminal, and Makase reads the program's desktop entry on your machine to settle that. With no entry the guess stands, and the plan shows it before anything changes.

If something fails, run `makase doctor` and open an issue with its output.

## More

- [docs/design.md](docs/design.md) covers how it works, the safety rules, the test scores and how to train your own model.
- [CHANGELOG.md](CHANGELOG.md) lists what changed in each release.
- The model and its card are at [thecsguy/makase-v2-GGUF](https://huggingface.co/thecsguy/makase-v2-GGUF). The models of releases before 0.4 are at [thecsguy/makase-GGUF](https://huggingface.co/thecsguy/makase-GGUF).

MIT for the code and Apache 2.0 for the model weights, like the [SmolLM2-135M](https://huggingface.co/HuggingFaceTB/SmolLM2-135M) base they were trained from. The model of 0.3.0 came under a license with a revenue limit on commercial use, and 0.3.1 replaced it.
