# Makase

Press a key, type what you want changed on your Omarchy desktop, press Enter.

[![The Makase text box on an Omarchy desktop](media/makase-launch-still.png)](media/makase-launch.mp4)

The picture is a frame of the [49 second launch video](media/makase-launch.mp4), which is an animated mock-up.

```
move the bar to the bottom
tokyo night
increase the mouse speed by 50%
change the background to sunset.jpg
let ctrl-a go to beginning of line and ctrl-e go to end of line
super shift y opens youtube
remind me in 10 min to call mom
```

A 343 MB model runs on your CPU, inside the `makase` binary. Nothing leaves the machine, and there is no daemon. The model can only pick from an allowlist of 62 `omarchy` commands, 214 Omarchy menu entries and 61 settings. Makase shows a plan before it changes anything.

"Makase" is Japanese for "leave it to me". Omarchy takes its name from omakase, the same word with an honorific.

## Install

You need an Omarchy desktop with shell plugins, which means `omarchy plugin list` works, on an x86_64 machine.

```
git clone https://github.com/itsthecsguy/makase
cd makase
./install.sh
```

The script runs four steps and prints each one. It never uses sudo.

1. **The binary.** Downloads `makase` to `~/.local/bin` and checks its SHA-256.
2. **The model.** Downloads 343 MB from [Hugging Face](https://huggingface.co/thecsguy/makase-GGUF) to `~/.local/share/makase/makase.gguf`, with a progress bar. It checks the SHA-256, and a download that was cut off resumes when you run the script again.
3. **The plugin.** Copies `plugin/` to `~/.config/omarchy/plugins/makase` and enables it.
4. **The key.** Binds `SUPER + CTRL + M` to open the box, unless something else already uses it.

It ends with `makase doctor`, which checks the machine and prints one line per finding.

| Option | What it does |
|---|---|
| `--key "SUPER + Y"` | Open the box with another key |
| `--no-key` | Leave the keybindings alone |
| `--build` | Build the binary from source instead of downloading it |
| `--uninstall` | Remove the plugin, the model, the binary and the key |

While this repository is private, step 1 downloads the binary through `gh`, so run `gh auth login` first. Without `gh` the script builds from source, which needs `sudo pacman -S --needed rust cmake base-devel git` and takes a few minutes.

To update, `git pull` and run `./install.sh` again.

## Use

Press `SUPER + CTRL + M`, type a request and press Enter. Makase shows what it is about to do. Press Enter again to apply it, or Esc to cancel. Type `undo` to reverse the last change.

One request can hold up to three changes, such as "tokyo night and bar at the top". If a detail is missing, Makase asks for it. If the request is outside what it does, it says so and changes nothing.

It also works from a terminal.

```
makase ask "make the window borders 4 pixels wide"   # prints a plan with an id
makase apply <id>
makase undo
makase doctor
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

## Status

Early. The binary, the model and the training pipeline are tested. The text box plugin and `install.sh` have not run on a real Omarchy desktop yet, so expect rough edges there. If something fails, `makase doctor` is the first thing to run.

## More

- [docs/design.md](docs/design.md) covers how it works, the safety rules, the model's test scores and how to train your own.
- The model and its card are at [thecsguy/makase-GGUF](https://huggingface.co/thecsguy/makase-GGUF).
