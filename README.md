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
  <a href="https://huggingface.co/thecsguy/makase-GGUF"><img src="https://img.shields.io/badge/model-343%20MB-orange" alt="Model, 343 MB"></a>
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

A 343 MB model runs on your CPU, inside the `makase` binary. Nothing leaves the machine. The model can only pick from an allowlist of 62 `omarchy` commands, 214 Omarchy menu entries and 61 settings, and Makase shows a plan before it changes anything.

"Makase" is Japanese for "leave it to me". Omarchy takes its name from omakase, the same word with an honorific.

## Install

```
omarchy plugin add https://github.com/itsthecsguy/omarchy-makase --enable
```

That is the whole install. You need Omarchy 4.5 or newer on an x86-64 CPU with AVX2, which covers Intel since 2013 and AMD since 2015.

Once enabled, the plugin sets itself up without sudo:

1. **The key.** It binds `SUPER + CTRL + M` to open the box. If that key already does something, Makase leaves it alone and sends a notification that says how to pick another.
2. **The model.** It downloads 343 MB from [Hugging Face](https://huggingface.co/thecsguy/makase-GGUF) to `~/.local/share/makase/makase.gguf` and checks the SHA-256. Open the box while it downloads and you see the progress. A download that was cut off resumes.
3. **The command.** It links `~/.local/bin/makase` to the binary in the plugin folder, so `makase` works in a terminal.

[omarchy-makase](https://github.com/itsthecsguy/omarchy-makase) is the plugin folder on its own: two QML files, the strings and the release binary. Each release there names the tag it was built from and the binary's SHA-256.

| Command | What it does |
|---|---|
| `makase setup --key "SUPER + Y"` | Open the box with another key |
| `makase setup --key "SUPER + M" --replace` | Take a key that already does something. `SUPER + M` minimizes a window on a stock Omarchy |
| `makase setup` | Run the setup again, with a progress bar in the terminal |
| `makase doctor` | Check the machine and print one line per finding |
| `omarchy plugin update io.github.itsthecsguy.makase` | Update. A newer model downloads on its own. Run `omarchy restart shell` after it so the running shell loads the new text box |

## Use

Press `SUPER + CTRL + M`, type a request and press Enter. Makase shows what it is about to do. Press Enter again to apply it, or Esc to cancel. Type `undo` to reverse the last change.

One request can hold up to three changes, such as "tokyo night and bar at the top". If a detail is missing, Makase asks for it. If the request is outside what it does, it says so and changes nothing.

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
- The binary has no network code. `makase setup` runs `curl` once to fetch the model, pinned to one revision and one SHA-256.

[docs/design.md](docs/design.md) has the full rules.

## Remove

```
makase setup --remove
omarchy plugin remove io.github.itsthecsguy.makase
```

The first command takes out the key, the model, the `makase` link and the undo history. The second removes the plugin folder.

## Build it yourself

```
git clone https://github.com/itsthecsguy/makase
cd makase
cargo test          # no model needed
./install.sh        # builds with the model runtime and installs that build
```

`install.sh` needs `sudo pacman -S --needed rust cmake base-devel git` and takes a few minutes. It fetches llama.cpp at the commit in `llama.commit`, builds a CPU-only binary of about 8 MB, and installs it the same way the plugin does. `./install.sh --uninstall` removes it.

## Status

Version 0.2.1. Early, and tested as far as one person can test it. Install, the model download, plans, apply, undo and remove all ran on a real Omarchy 4.5.0 laptop.

- The model scores 98.6% on 140 held-out requests written by hand, and 98.3% on 420 requests built on app names it never saw in training. [The model card](https://huggingface.co/thecsguy/makase-GGUF) has every score and the known misses.
- A request takes about 0.75 seconds from Enter to plan on a 2021 laptop with an i7-1185G7. That counts loading the model, which happens on every request. The first one after a boot takes longer while the file comes off the disk.
- The model's most common miss is binding a key to a program it has never heard of, where it must guess between a window app and a terminal program. Makase reads the program's desktop entry on your machine to settle that. With no entry the guess stands, and the plan shows it before anything changes.

If something fails, run `makase doctor` and open an issue with its output.

## More

- [docs/design.md](docs/design.md) covers how it works, the safety rules, the test scores and how to train your own model.
- [CHANGELOG.md](CHANGELOG.md) lists what changed in each release.
- The model and its card are at [thecsguy/makase-GGUF](https://huggingface.co/thecsguy/makase-GGUF).

MIT for the code. The model weights are Apache 2.0, like the Qwen3.5 base they were trained from.
