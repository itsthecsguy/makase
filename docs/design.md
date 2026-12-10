# Makase design notes

Press a key, type what you want changed on your Omarchy desktop, press Enter.

"Makase" is Japanese for "leave it to me". Omarchy takes its name from omakase, the same word with an honorific.

```
move the bar to the bottom              ->  omarchy bar position bottom
tokyo night                             ->  omarchy theme set "Tokyo Night"
remind me in 10 min to call mom         ->  omarchy reminder 10 "call mom"
super shift y opens youtube             ->  o.bind("SUPER + SHIFT + Y", "YouTube", { webapp = "https://youtube.com" })
increase the mouse speed by 50%         ->  hl.config({ input = { sensitivity = 0.5 } })
change the background to sunset.jpg     ->  omarchy theme bg set ~/Pictures/sunset.jpg
let ctrl-a go to beginning of line
  and ctrl-e go to end of line          ->  CTRL + A presses HOME, CTRL + E presses END, in every app
```

A small model runs on your CPU, inside the `makase` binary. Nothing leaves the machine. The only background work is setup, which runs when the plugin loads and exits when the key is bound and the model is in place.

## Status

Early. The binary, the model and the training pipeline work and are tested. Version 0.2 ran end to end on one real Omarchy 4.5.0 laptop: install, download, plan, apply, undo and remove.

| Part | State |
|---|---|
| Allowlist, argument checks, risk tiers | Done. 62 command rules, 214 menu entries and 61 settings. The first 38 rules are checked against the command list a real Omarchy 4.5.0 laptop printed |
| Settings, key remaps, autostart | Written from Hyprland 0.56 and Omarchy 4.5 sources, unit tested against a fake `hyprctl`. The window gaps setting was applied and undone on a real laptop, the rest were not |
| Keybinding writer with conflict check and rollback | Done, unit tested against a fake `hyprctl` |
| Undo journal | Done, unit tested |
| Model inside the binary | Done. llama.cpp linked statically, CPU only |
| Fine-tuned model | Trained and published on Hugging Face. See [the model](#the-model) |
| Text box plugin | Done. Ran on a real Omarchy 4.5.0 laptop, typed by a person and driven by a script |
| `omarchy plugin add` install | Done. Ran on the same laptop: key bound, model downloaded and checked, command linked |
| `install.sh` | Ran in a throwaway home on a Linux box with stand-in `omarchy` and `hyprctl`. Not run on a real desktop |

## How it works

The text box in `plugin/Makase.qml` runs the `makase` binary that sits next to it in the plugin folder, and reads one JSON event per line.

```
makase ask "move the bar to the bottom"
{"event":"proposal","id":"18a3f0c2","tier":"apply","summary":"Move the bar to the bottom","detail":"omarchy bar position bottom","replaces":null}

makase apply 18a3f0c2
{"event":"applied","summary":"Move the bar to the bottom","undoable":true}

makase undo
{"event":"undone","summary":"Move the bar to the bottom"}
```

`ask` does five things.

1. Reads the machine's own lists with `omarchy commands --all --json`, `omarchy theme list` and `omarchy font list`.
2. Builds a grammar from the allowlist, those lists and the request. A command this Omarchy lacks, or a theme that is not installed, is not in the grammar.
3. Runs the model under that grammar. The reply is one to three short lines, one action each.
4. Parses each line into an action and checks it against the allowlist again.
5. Prints a plan. Nothing changes until `makase apply`.

The model can say these things.

```
["bar","position","bottom"]
{"bind":"SUPER + SHIFT + E","label":"Email","webapp":"https://app.hey.com"}
{"bind":"CTRL + A","key":"HOME"}
{"bind":"SUPER + Q","do":"close-window"}
{"bind":"SUPER + N","run":["toggle","nightlight"]}
{"unbind":"SUPER + F"}
{"set":"input.sensitivity","to":"up 50%"}
{"start":"slack"}
{"ask":"Which theme?"}
{"handoff":"Makase does not run commands or touch files."}
```

A command is a list of words for `omarchy`. A keybinding names its keys and one typed target: something to open, a key to press, a window action from a fixed list, or an allowlisted command. `set` changes one setting from the table in `src/settings.rs`. `start` launches a program at login. A question means the request left out a detail. A handoff means the request is real but outside what Makase does.

For a keybinding that opens a program, the binary looks for the program's `.desktop` file in the usual application folders. An entry with `Terminal=true` makes it a terminal binding and any other entry makes it a window binding, whatever the model picked. With no entry the model's pick stands.

A request can hold up to three changes, and the reply then has one line per change. A question or a handoff is always the whole reply. If a later step fails, `apply` undoes the earlier ones.

### Names are copied, not spelled

A small model garbles names it has never seen. An early version turned `pavucontrol` into `pavu` and `ubuntuforums.org` into `ubentufim.org`. So for a keybinding, an autostart entry or a dock pin, the grammar lists the words of the request, and the app name has to be one of them. A web address typed in the request has to come back as typed. A background is any run of one to three words of the request, and the binary then looks for a file by that path or name in the theme's backgrounds, `~/Pictures` and `~/Downloads`. The model still decides which word is the app. It no longer spells it.

Seven commands are exempt because nobody types them: `code`, `nvim`, `hx`, `ghb`, `xournalpp`, `element-desktop` and `telegram-desktop`. A site named without its address, such as "youtube", still comes from the model's memory.

The cost is that a typo in an app name stays a typo. "bind super+f to frecad" binds `frecad`, and the plan on screen shows it before anything is written.

## What it can change

Through `omarchy` commands: themes and fonts from the lists your machine reports, installing a theme from a repository address and removing one. A background by file or name, or the next one. Bar position and background. Dock position, auto-hide and pinned apps. Window corners, transparency, gaps on or off and the default layout. Display scaling, by step or exact. The laptop's own screen on, off or mirrored. Text size. Night light, screen and keyboard brightness, volume, microphone mute, audio output, Bluetooth, touchpad, touchscreen. Power profiles. Wi-Fi band and DNS. Stay-awake and do not disturb. Reminders. Screenshots. Default browser, terminal and editor. Lock, log out, restart and shut down. Restarting Wi-Fi, Bluetooth, audio or the shell.

Through settings, each with an exact value, a relative change or a reset: pointer speed and acceleration, scrolling, touchpad taps and gestures, key repeat rate and delay, keyboard layouts, Caps Lock and modifier swaps, the compose key, gap sizes, border size and colors, corner radius, opacity, dimming, blur, shadows, snapping, tearing, variable refresh rate, cursor hiding, zoom, idle lock and screensaver times, the bar clock's format and the volume as a percentage.

Through the Omarchy menu: any of its 214 entries, such as installing or removing a listed app, updating the system, screen recording, the color picker, the timezone, the fingerprint reader or a config file opened in the editor. Makase opens the entry and Omarchy's own flow takes over.

Keybindings can open an Omarchy launcher (browser, terminal, editor, file manager, Spotify, Signal, 1Password), any app or terminal program by name, a web app, an Omarchy menu or a shell panel. They can press another key ("ctrl-a goes to the beginning of the line"), run one of 58 window actions such as close, fullscreen, focus left or workspace 3, or run an allowlisted command. A keybinding can also be removed.

`makase policy` prints the full table.

## Setup

`omarchy plugin add` clones the plugin repository and runs nothing from it, so the plugin sets itself up when Omarchy loads it. The manifest declares two kinds. `overlay` is the text box. `service` is `plugin/Service.qml`, which Omarchy loads as soon as the plugin is enabled and again each time the desktop starts. It runs `makase setup --auto`.

Setup does three things.

1. Links `~/.local/bin/makase` to the binary in the plugin folder. A real file already at that path is left alone.
2. Binds `SUPER + CTRL + M` to the text box through the same planner as any other keybinding, so a key that is taken is never replaced. This happens once. `~/.local/state/makase/setup-key` records it, and a key the user later removes stays removed.
3. Downloads the model when the file in the data directory is missing or is not the size this build expects. `curl` writes to `makase.gguf.part` and resumes a cut-off download. The binary checks the size and the SHA-256, then renames the file into place.

The address in `src/setup.rs` names one revision of the Hugging Face repository, so the file behind it cannot change. A release that ships a new model changes the address, the size and the hash, and the next setup run fetches it.

One download runs at a time. Setup takes a lock on `makase.gguf.lock`. A second setup, such as the one the text box starts when a request arrives before the model, reports the first one's progress and returns when it finishes. `curl` is started so that it dies with the setup process that owns it.

`makase ask` prints `{"event":"setup","need":"model"}` instead of a plan when the model is not there. The text box answers by running `makase setup --model-only`, draws the `download` events as a progress bar, and asks again on `ready`.

`makase setup --remove` deletes the tagged binding line, the model, the command link and the state directory. `omarchy plugin remove` deletes the plugin folder.

The plugin repository, [omarchy-makase](https://github.com/itsthecsguy/omarchy-makase), is built by `tools/publish-plugin.sh` from `plugin/`, the license and the binary of a release.

## Safety rules

- **Default deny.** A command runs only if a rule in `src/policy.rs` matches it and accepts its arguments.
- **The installed Omarchy has the last word.** The command must appear in that machine's `omarchy commands --all --json`, and must not be hidden or marked as needing sudo. A subcommand such as `bar position` must appear in the usage text of its command.
- **No shell.** Commands run as argument lists. Flags are refused.
- **The risk tier comes from the rule**, never from the model. Changing a default app, logging out, shutting down and turning off Bluetooth or the touchpad always ask first.
- **The request is data.** Makase tokenizes it without special tokens, so typed text cannot open or close a chat turn.
- **Keybindings and settings are rendered by the binary.** There is no raw command target and no raw Lua. A setting is one tagged line in `input.lua` or `looknfeel.lua` with a value the table's range accepts. After writing a line, Makase runs `hyprctl reload` and `hyprctl configerrors`, and removes the line if Hyprland reports anything.
- **The menu is an allowlist too.** Each of the 214 routes is listed in `src/routes.rs`. 167 of them ask first, including every install, removal, update and reset.
- **Undo reads the old value first.** If the old value can't be read or fails the same checks as a new value, the change is recorded as having no automatic undo.
- **A saved plan is not trusted.** `apply` runs every check again.

The grammar is there for accuracy. The checks after it are there for safety, and they do not depend on the model behaving.

## The model

`makase-0.8B-32k-Q4_K_M.gguf` is Qwen3.5-0.8B with every weight fine-tuned on about 121,000 examples, its vocabulary cut from 248,320 tokens to 32,000, then quantized. It is 343 MB. It is on Hugging Face at [thecsguy/makase-GGUF](https://huggingface.co/thecsguy/makase-GGUF), next to the 535 MB model from before the cut. `hf/stage` holds the same files, and `hf/upload.sh` publishes them.

Scores are exact matches of the whole reply, through the real binary.

| Test | Rows | 343 MB | 535 MB |
|---|---|---|---|
| Five hand-written tests | 752 | 734 | 735 |
| Unseen names | 420 | 413 | 402 |
| Held-out generated rows | 600 | 596 | 596 |

The hand tests are not clean. The misses of the first four shaped the training data, and I wrote the fifth knowing what the data covers. The one-row gap between the two models is smaller than the gap between two training runs on the same data.

The unseen-names test is 420 requests built on Debian package names that no training request contains. It checks that the model can still copy a name it has never seen after the vocabulary cut. All 7 misses of the 343 MB model are the choice between a desktop app and a terminal program, which nobody can settle from the name alone.

On an Intel Core Ultra 5 250K Plus with 6 threads, the model reads the full prompt in about 250 ms and writes its reply, 12 tokens on average, in about 150 ms. The speed on the Omarchy laptop is not measured yet.

`hf/stage/README.md` is the model card, with per-test scores, the known misses, the prompt format and how the data was made.

## Build

```
cargo test                                 # no model needed
cargo build --release --features llama     # the real binary
```

The `llama` feature needs cmake and a C++ compiler. It expects llama.cpp at `vendor/llama.cpp`, or wherever `MAKASE_LLAMA_SRC` points, and links it statically. The binary is about 8 MB and depends on libc only.

`makase setup` puts the model at `~/.local/share/makase/makase.gguf`. `MAKASE_MODEL` points the binary at another file. `makase doctor` checks the result.

`tools/build-release.sh` is the build every release uses. It fetches llama.cpp at the commit in `llama.commit` and refuses a binary that needs a glibc newer than 2.39.

| Variable | Meaning |
|---|---|
| `MAKASE_MODEL` | Path to the GGUF file |
| `MAKASE_THREADS` | CPU threads. Default is the number of physical cores, at most 8 |
| `MAKASE_TIMING` | Print token counts and timings to stderr |
| `MAKASE_CPU=native` | At build time, compile for this CPU instead of plain AVX2 |

`makase propose '<action json>'` plans from an action and skips the model. Use it to test everything after the model.

## Layout

```
src/action.rs    what the model may say
src/policy.rs    the allowlist, risk tiers and undo methods
src/catalog.rs   the machine's own Omarchy command list
src/grammar.rs   the grammar the model decodes under
src/settings.rs  the settings table: value shapes, ranges and where each one is stored
src/routes.rs    the Omarchy menu entries Makase may open
src/hints.rs     the words, web addresses and file names a reply may copy from the request
src/prompt.rs    the prompt, in the exact form the model was trained on
src/wire.rs      the model's short reply format
src/model.rs     loads the model and caches the evaluated prompt
shim/            the only C++: a small wrapper over llama.cpp
src/plan.rs      action in, readable plan or refusal out
src/bind.rs      keybinding checks and the Lua line
src/apply.rs     runs a plan, records the undo step
src/journal.rs   append-only change log
src/system.rs    process and path access, with a fake for tests
src/setup.rs     first-run setup: the model download, the key, the command link, removal
plugin/          the Omarchy shell plugin: manifest, the text box, the setup service, strings
tools/           the release build, the plugin repository publisher, the plugin checks
train/           builds the training data and fine-tunes the model
hf/              the Hugging Face model card and upload script
install.sh       builds from source and installs that build
```

## Training your own

The steps below rebuild the model from nothing. They need a GPU with about 24 GB for the teacher.

```
makase policy > train/policy.json     # the rules, straight from the binary
python train/gen.py                    # a teacher model writes requests for every rule
python train/verify.py                 # the teacher must pick each request's rule back out of a line-up
python train/build.py                  # adds train/plain.py, writes rows of {themes, fonts, request, answer}
makase check train/data/train.jsonl   # every answer must pass the binary's own checks
python train/finetune.py --base Qwen3.5-0.8B --data train/data/train.jsonl --val train/data/val.jsonl --out runs/0.8B --chunk 8 --lr 3e-5
python train/cut.py 32000              # picks the 32,000 tokens to keep
python train/rare.py                   # adds rows with rare app and file names
CUT=32000 python train/finetune_cut.py --base runs/0.8B/hf --data train/data/train-aug.jsonl --val train/data/val.jsonl --out runs/0.8B-cut --epochs 1 --chunk 8 --lr 1e-5
SRC_TAG=0.8B-cut python train/cut.py 32000   # writes the GGUF with the cut vocabulary
MAKASE_MODEL=makase.gguf python train/eval.py train/testset3.jsonl path/to/makase
```

The last four training steps shrink the file from 535 MB to 343 MB. The base model has 248,320 tokens and the training prompts use 11,177 of them. `cut.py` keeps those, the 256 byte tokens, the control tokens and the earliest ASCII merges up to 32,000, then removes the other rows of the embedding table and the merges that lead to them. Any text still tokenizes, because every byte is kept. `finetune_cut.py` trains with text split the way the cut tokenizer splits it, and `rare.py` gives it names to practise on that split into small pieces. `cut.py` checks that the cut tokenizer splits kept text exactly as before. The scripts expect the work directory layout of the training box and take its path from `MAKASE_WORK`.

`train/spec.py` and `train/more.py` say in plain words what each rule, setting and menu entry means, and hold the pools of themes, fonts, apps and sites the examples draw from. `train/plain.py` holds short phrasings written by hand, such as "quieter" and "too bright", because the teacher writes full sentences and people do not. It also writes requests from patterns where a name or number can be anything: a remap of any key, a background by any name, a gap of any size. `build.py` joins two or three requests into one row so the model learns to answer with several lines.

`train/names-a.jsonl`, `names-b.jsonl` and `names-c.jsonl` are 420 requests built on Debian package names that no training request contains. `names.py` wrote them, and they test whether the model can copy a name it has never seen.

`train/testset.jsonl` through `testset5.jsonl` are 752 requests written by hand. The fourth and fifth cover settings, remaps, the menu and requests with several changes. `build.py` drops any training row whose text matches one of them. `eval.py` scores through the real binary, grammar included, so the number is what a user gets.

Rust and Python share `tests/fixtures/prompt.json`, `wire.json` and `hints.json`. If the prompt, the reply format or the copy rule drifts between the two, a test fails on both sides.

## Checked on a real Omarchy 4.5.0 laptop

- The shape of `omarchy commands --all --json`. Routes carry a leading `omarchy` word, and `bar` and `dock` take their subcommands as arguments.
- `bar position`, `bar background`, `dock position`, `dock autohide`, `hyprland corners`, `hyprland window transparency` and `hyprland workspace layout default` print the bare current value when run with no argument. Undo depends on this.
- `display text size` prints `text size: 12 (default) px`, so its undo reads that line.
- A clean `hyprctl configerrors` prints two empty lines.
- `omarchy menu keybindings --print` prints `SUPER SHIFT + B   → Browser`, with two chords for one action joined by ` / `.
- `omarchy plugin add https://github.com/itsthecsguy/omarchy-makase --enable` finishes in about 3 seconds. The shell loads `Service.qml` at once, setup binds the key, links `makase` into `~/.local/bin`, sends one notification and downloads the model. The download took 16 seconds on that connection, and the size and checksum matched.
- A rescan and a shell restart leave one binding line and start no second download.
- `makase doctor` passes, and `omarchy plugin validate` accepts the plugin.
- Ten typed requests each gave a sensible plan or a refusal. The prompt took 83 to 125 ms and the reply 110 to 422 ms on an i7-1185G7. The first request after install took 814 ms for the prompt. A whole `makase ask` run, model load included, took 714 to 752 ms.
- Apply and undo for the bar position, the window gaps and a key that replaced a default binding. The gaps file was byte for byte the same after undo.
- With the model deleted, the text box shows the download bar, then "Checking the download", then the plan for the request that was waiting.
- `makase setup --remove` and `omarchy plugin remove` leave nothing behind. Compared with before the install, the only differences after a reinstall are one binding line and the plugin's entry in `shell.json`.
- Omarchy 4.5 has no `Color.warning`. The text box falls back to the accent color there.
- The running shell keeps the old QML after `omarchy plugin update` until `omarchy restart shell`.

## Not checked yet

1. A physical press of `SUPER + CTRL + M`. The test opened the box through the shell's own command, because a synthetic key press does not trigger Hyprland bindings. The binding line is in place and Hyprland lists it.
2. `install.sh`, the source build path, on a real desktop.
3. Closing the box while a change is being applied. On the laptop, 0.2.0 lost the change when Escape followed Enter with no gap, because Omarchy unloads the box on close and kills what it started. From 0.2.1, apply and undo work in a second process with its own session. On a Linux box with a stand-in `omarchy` that takes three seconds, the change finished after the started process got SIGKILL, and the command it ran kept its default signal handling.
4. Every setting line, key remap, window action, menu entry and autostart line on a real Hyprland. Three were applied and undone on the laptop. The rest are written from the 0.56 and Omarchy 4.5 sources and tested against a fake.
5. What `omarchy toggle bar on` does. It sets a flag named `bar-off`, so Makase only uses the plain toggle for now.
6. Omarchy releases other than 4.5.0. `makase doctor` lists any rule the installed release lacks, and those rules are left out of the grammar.

## Not built yet

- Monitor resolution, rotation and refresh rate, cursor and icon themes, and a night light temperature. Makase hands these off.
- Keybindings that run a shell command or type text.
- Follow-up turns. After a question, the user types the full request again.
- An AUR package.
- Builds for ARM, or for x86-64 CPUs without AVX2.
