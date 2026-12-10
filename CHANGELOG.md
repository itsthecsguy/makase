# Changelog

## 0.2.1

- Closing the text box while a change is being applied no longer stops it. Omarchy unloads the box when it closes and kills whatever the box started, so 0.2.0 could lose a change if you pressed Escape right after Enter. `makase apply` and `makase undo` now do their work in a second process that keeps going, and the box waits for a running change before it tells Omarchy it has closed.
- Long detail lines in the text box wrap between words.
- A reminder plan reads "Remind me in 10 minutes: call mom".
- The README shows a screen recording and a screenshot from a real Omarchy 4.5 laptop.

## 0.2.0

Install is one command now.

```
omarchy plugin add https://github.com/itsthecsguy/omarchy-makase --enable
```

- The plugin ships the `makase` binary in its own folder and sets itself up when Omarchy enables it. A background service binds `SUPER + CTRL + M` once, links `makase` into `~/.local/bin`, and downloads the model.
- `makase setup` downloads the 343 MB model with a progress bar, checks its SHA-256 and resumes a download that was cut off. Two setups running at once share one download.
- The text box shows the download's progress on first run and then runs the request that was waiting.
- A release that expects a newer model fetches it the next time the plugin loads.
- `makase setup --key "SUPER + Y"` moves the box to another key, and `--replace` takes a key that already does something. A plain `makase setup` never changes a key you chose. `makase setup --remove` takes out the key, the model, the command link and the undo history.
- A keybinding for a program now follows that program's desktop entry: a window app is launched, a terminal program opens in a terminal. This was the model's most common miss.
- Plans that touch something you rely on, such as Bluetooth or shutting down, are flagged in the text box.
- The text box shows why a request was refused, such as "That theme is not installed."
- The text box no longer uses a color that only Omarchy 4.6 has.
- The plugin id is now `io.github.itsthecsguy.makase`, as the Omarchy plugin marketplace asks.
- `install.sh` builds from source and installs that build. It no longer downloads a binary.
- Errors print as plain text at a terminal and as JSON when another program reads them.
- CI runs the tests, the lints and a full release build on every push. A `v*` tag builds and publishes the release.

## 0.1.0

First release. The binary, the 343 MB model, the text box plugin and an installer script.
