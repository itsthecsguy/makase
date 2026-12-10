# Makase

Press a key, type what you want changed on your Omarchy desktop, press Enter.

![The Makase text box on an Omarchy desktop](preview.png)

```
move the bar to the bottom
tokyo night
increase the mouse speed by 50%
change the background to sunset.jpg
super shift y opens youtube
remind me in 10 min to call mom
```

A 343 MB model runs on your CPU. Nothing leaves the machine. The model can only pick from an allowlist of Omarchy commands, menu entries and settings, and Makase shows a plan before it changes anything.

This repository is the installable plugin. The source, the tests and the training code are at [itsthecsguy/makase](https://github.com/itsthecsguy/makase).

## Install

```
omarchy plugin add https://github.com/itsthecsguy/omarchy-makase --enable
```

That is the whole install. Once the plugin is enabled it does three things on its own, without sudo:

1. Binds `SUPER + CTRL + M` to open the box. If that key already does something, Makase leaves it alone and sends a notification that says how to pick another.
2. Downloads the model, 343 MB, from [Hugging Face](https://huggingface.co/thecsguy/makase-GGUF) to `~/.local/share/makase/makase.gguf` and checks its SHA-256. Open the box while it downloads and you see the progress. A download that was cut off resumes.
3. Links `~/.local/bin/makase` to the binary in this folder, so `makase` works in a terminal.

To use another key:

```
makase setup --key "SUPER + Y"
```

The box moves to the new key. Add `--replace` to take a key that already does something, such as `SUPER + M`, which minimizes a window on a stock Omarchy.

## Use

Press `SUPER + CTRL + M`, type a request and press Enter. Makase shows what it is about to do. Press Enter again to apply it, or Esc to cancel. Type `undo` to reverse the last change.

One request can hold up to three changes, such as "tokyo night and bar at the top". If a detail is missing, Makase asks for it. If the request is outside what it does, it says so and changes nothing.

It can change themes, fonts, backgrounds, the bar and the dock, gaps and borders, pointer and keyboard settings, volume and brightness, keybindings, apps that start at login, and anything in the Omarchy menu. `makase policy` prints the full list.

`makase doctor` checks the machine and prints one line per finding. Run it first if something fails.

## What you need

- Omarchy 4.5 or newer.
- An x86-64 CPU with AVX2, which covers Intel since 2013 and AMD since 2015.
- `curl` and `sha256sum`, which Omarchy ships with.
- 343 MB of disk for the model.

## What is in this folder

| File | What it is |
|---|---|
| `Makase.qml` | The text box |
| `Service.qml` | Runs `makase setup --auto` when the plugin loads |
| `bin/makase` | The program that does the work, 8 MB, built from [the source](https://github.com/itsthecsguy/makase) by its release workflow |
| `i18n/en.json` | The strings |

The commit message of each release names the source tag and the SHA-256 of `bin/makase`. The same file is attached to that tag's [release](https://github.com/itsthecsguy/makase/releases) as `makase-x86_64-linux`, so you can compare them.

```
sha256sum ~/.config/omarchy/plugins/io.github.itsthecsguy.makase/bin/makase
```

To run your own build instead, clone the source and run its `install.sh`.

## Update

```
omarchy plugin update io.github.itsthecsguy.makase
omarchy restart shell
```

The running shell keeps the old text box until it restarts. When an update expects a newer model, Makase downloads it the next time the plugin loads.

## Remove

```
makase setup --remove
omarchy plugin remove io.github.itsthecsguy.makase
```

The first command takes out the key, the model, the `makase` link and the undo history. The second removes this folder.

## License

MIT for the code. The model weights are Apache 2.0, like the Qwen3.5 base they were trained from.
