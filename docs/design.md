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

A small model runs on your CPU, inside the `makase` binary. Your requests never leave the machine. The only background work is setup, which runs when the plugin loads. It binds the key, fetches the model, looks once a day for a newer release and exits.

## Status

Early. The binary, the model and the training pipeline work and are tested. Version 0.2 ran end to end on one real Omarchy 4.5.0 laptop: install, download, plan, apply, undo and remove. The updates to 0.3.0, 0.3.1 and 0.3.2 ran on the same laptop. The aarch64 build runs on ARM Linux in CI and has not run on an ARM Omarchy desktop.

| Part | State |
|---|---|
| Allowlist, argument checks, risk tiers | Done. 62 command rules, 214 menu entries and 61 settings. The first 38 rules are checked against the command list a real Omarchy 4.5.0 laptop printed |
| Settings, key remaps, autostart | Written from Hyprland 0.56 and Omarchy 4.5 sources, unit tested against a fake `hyprctl`. The window gaps setting was applied and undone on a real laptop, the rest were not |
| Keybinding writer with conflict check and rollback | Done, unit tested against a fake `hyprctl` |
| Undo journal | Done, unit tested |
| Model inside the binary | Done. llama.cpp linked statically, CPU only, built for x86-64 with AVX2 and for aarch64 |
| Fine-tuned model | Trained and published on Hugging Face. See [the model](#the-model) |
| Text box plugin | Done. Ran on a real Omarchy 4.5.0 laptop, typed by a person and driven by a script |
| `omarchy plugin add` install | Done. Ran on the same laptop: key bound, model downloaded and checked, command linked |
| `install.sh` | Ran in a throwaway home on a Linux box with stand-in `omarchy` and `hyprctl`. Not run on a real desktop |

## How it works

The text box in `plugin/ui/Makase.qml` runs `bin/makase` in the plugin folder and reads one JSON event per line. `bin/makase` is an sh script. It reads the processor type from `/proc/sys/kernel/arch` and replaces itself with `bin/x86_64/makase` or `bin/aarch64/makase`, so one plugin folder serves both.

```
makase ask "move the bar to the bottom"
{"event":"proposal","id":"18a3f0c2","tier":"apply","summary":"Move the bar to the bottom","detail":"omarchy bar position bottom","replaces":null,"changed":false}

makase apply 18a3f0c2
{"event":"applied","summary":"Move the bar to the bottom","undoable":true}

makase undo
{"event":"undone","summary":"Move the bar to the bottom"}
```

The text box runs `makase ask` with no words after it and writes the request to the binary's standard input. A command line is in the process list for every user of the machine to read, and standard input is not. A terminal can still pass the request as words.

`ask` does five things.

1. Reads the machine's own lists: what `omarchy commands --all --json`, `omarchy theme list` and `omarchy font list` print. They come from a kept copy while nothing on disk has changed. See the next section.
2. Builds a grammar from the allowlist, those lists and the request. A command this Omarchy lacks, or a theme that is not installed, is not in the grammar.
3. Runs the model under that grammar. The reply is one to three short lines, one action each.
4. Parses each line into an action and checks it against the allowlist again.
5. Prints a plan. Nothing changes until `makase apply`.

### Lists kept between requests

The three lists cost three runs of the `omarchy` script, and on the test laptop that was the larger part of the wait for a plan. `src/lists.rs` keeps the answers in `~/.local/state/makase/lists.json`, next to a mark of the files they are made from.

- The command list is read out of the `omarchy-*` scripts in the folder `omarchy` runs from. The mark holds the name, size and modification time of each.
- The theme list is the folders under `~/.config/omarchy/themes` and Omarchy's own `themes`. The mark holds their names.
- The font list comes from fontconfig. The mark holds the modification time of every folder under the user's and the system's font folders, which changes when a font arrives or leaves.

A request works the mark out again, which is a few hundred `stat` calls and no process. If it fits the kept one, the kept lists are used. If not, Makase asks Omarchy and keeps the new answer. A list that came back empty is used for that request and not kept, because a failed command should not be what later requests read. The background service asks Omarchy at every login whatever the mark says, so a change the mark cannot see lasts one session at most.

Only planning reads the kept lists. `makase apply` runs `omarchy commands --all --json` itself every time and checks the plan against that. The rule that the installed Omarchy has the last word on what Makase may run does not rest on a copy.

### The first request

Three things used to make the first request after login slower than the rest: the model file had to come off the disk, the fixed part of the prompt had no saved state, and before 0.3.1 the lists were asked for anyway. The background service now ends by asking Omarchy for the lists and running the model once with an empty reply. That run reads the whole model into memory and writes the prompt state.

Memory the system needs for something else is taken back, and a model that was read at login may be gone from it hours later. So the text box runs `makase warm` as it opens. It reads the model file and the prompt state front to back, which costs next to nothing when they are still in memory, and it brings the lists up to date if their mark has changed. The request is typed in the meantime.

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

`apply` builds the plan again from the saved actions, against the desktop as it is at that moment. If the result reads differently from what the user saw, because a key got bound, a file moved or a setting changed in between, nothing is applied. `apply` saves the new plan under the same id and prints it as a `proposal` with `"changed":true`, and the box shows it and waits for another Enter.

"undo", "undo that", "revert" and a few more phrasings typed into the box reverse the last change without going through the model.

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

Setup does three things. Run with `--auto`, it then gets the first request ready, as described above.

1. Links `~/.local/bin/makase` to `bin/makase` in the plugin folder, the script that starts the binary for this processor. A real file already at that path is left alone. So is a link that points anywhere but into the plugin folder, unless the user runs `makase setup --link`. Removal follows the same rule.
2. Binds `SUPER + CTRL + M` to the text box through the same planner as any other keybinding, so a key that is taken is never replaced. This happens once. `~/.local/state/makase/setup-key` records it, and a key the user later removes stays removed.
3. Downloads the model when the file in the data directory is missing or is not the one this build expects. Two models of the same design are the same size to the byte, so the size alone cannot tell an update from the model before it. Setup writes the model's SHA-256 to `makase.gguf.sha256` once it has checked the file, with the size and modification time the file had then. Later runs compare that stamp with the hash in the build. A model with no stamp, or one whose size or time no longer match its stamp, is hashed again before anything trusts it. A setup the user runs by hand hashes the file whatever the stamp says. `curl` writes to `makase.gguf.<hash>.part` and resumes a cut-off download. The hash in the name keeps the leftovers of one model from being continued with the bytes of another. `curl` may fetch what is left of the model's size and no more, over HTTPS only, and setup stops a download that grows past the size or runs longer than an hour. The binary checks the size and the SHA-256, then renames the file into place, so the old model stays whole until the new one is.

The address in `src/setup.rs` names one revision of the Hugging Face repository, so the file behind it cannot change. A release that ships a new model changes the address, the size and the hash, and the next setup run fetches it.

One download runs at a time. Setup takes a lock on `makase.gguf.lock`. A second setup, such as the one the text box starts when a request arrives before the model, reports the first one's progress and returns when it finishes. `curl` is started so that it dies with the setup process that owns it.

`makase ask` prints `{"event":"setup","need":"model"}` instead of a plan when no model Makase shipped is there. A file with any other checksum counts as missing and is never loaded. `MAKASE_MODEL` and a system-wide install are the user's own choice and are used as they are. The text box answers by running `makase setup --model-only`, draws the `download` events as a progress bar, and asks again on `ready`.

Setup also brings the state directory of an older release up to date. Releases before 0.3 stored each request in the undo history and left the directory readable by other users. Setup takes the requests out and closes the directory, the history and the waiting plan to everyone but the user.

`makase setup --remove` deletes the tagged binding line, the model, the command link and the state directory. `omarchy plugin remove` deletes the plugin folder.

The plugin repository, [omarchy-makase](https://github.com/itsthecsguy/omarchy-makase), is built by `tools/publish-plugin.sh` from `plugin/`, the license and the binary of a release.

### Updates

`omarchy update` does not touch plugins. A Makase update arrives when the user runs `omarchy plugin update`, which fast-forwards the plugin folder to the newest commit of the plugin repository, checks the manifest and reloads the plugins.

That reload reads every manifest again and builds the plugins anew, but the running shell remembers each folder it has loaded QML from until it restarts. A changed file in a folder it knows still comes from memory. A new file in such a folder is refused with "File name case mismatch", which is what a first attempt with hashed file names ran into. So through 0.3.0 the old text box stayed in place after an update until `omarchy restart shell`. `tools/publish-plugin.sh` now publishes the QML in a folder whose name carries a hash of its contents, such as `ui-f97e7f0d/`, and points the manifest into it. Changed QML means a folder the shell has never seen, and the shell reads it from disk during the reload. `plugin/ui/` in this repository keeps the plain name.

Nothing in Omarchy tells the user that a plugin has a newer release, so Makase looks for itself. The background service runs `git ls-remote --tags` against the repository the plugin folder was cloned from. So does a request when the last look is more than a day old, because a desktop that stays up for weeks never starts the service again. If the highest `vX.Y.Z` tag is above the running version, Makase sends one desktop notification with the update command, and `makase doctor` and `makase updates` repeat it. A look that fails is tried again after an hour. The call asks for a list of tags and sends nothing about the user, the desktop or the requests. `makase updates off` stops it. `~/.local/state/makase/updates.json` holds what it learned.

A release may expect a newer model. The reload after `omarchy plugin update` starts the background service again, and the service starts the download. Until the new file is in place and has passed its checksum, the model that is already there answers requests, as long as it is one an earlier release shipped. `src/setup.rs` lists the sizes and hashes of those. A request also starts the download when nothing else has, in a process that outlives the text box. The box shows a download bar only when there is no usable model at all, which is the first run.

A release goes out in this order, so that no step points at something that is not there yet.

1. Upload the model to Hugging Face. Old revisions stay. Every released build names one revision, and a user who goes back to an older build downloads that model again.
2. Put the new address, size and hash in `src/setup.rs`, and move the old size and hash into the list of earlier models there, so the old model keeps answering while the new one downloads. Tag the release and let the release workflow build the binary.
3. Run `tools/publish-plugin.sh --candidate <version>`. It pushes the release commit to a branch of the plugin repository that no installed copy follows. Point one real machine at that branch, run `omarchy plugin update` there and try the box. Then `tools/publish-plugin.sh --promote <version>` fast-forwards the default branch to that same commit and tags it. `--push` does both at once, untested. The history of the default branch is never rewritten: an update is a fast-forward, and a rewritten history leaves every installed copy unable to update.
4. Open a plugin verification request at the marketplace for the new commit. Until a maintainer approves it, the listing says "Update unverified".

`tools/update-rehearsal.sh` replays an update on a Linux machine with stand-ins for the desktop commands: the previous release's binary and model, then a build that expects another model, then one that expects a third model of the same size. It also checks the release notice against a local repository with a newer tag.

## Safety rules

- **Default deny.** A command runs only if a rule in `src/policy.rs` matches it and accepts its arguments.
- **The installed Omarchy has the last word.** The command must appear in that machine's `omarchy commands --all --json`, and must not be hidden or marked as needing sudo. A subcommand such as `bar position` must appear in the usage text of its command.
- **No shell.** Commands run as argument lists. Flags are refused.
- **The risk tier comes from the rule**, never from the model. Changing a default app, logging out, shutting down and turning off Bluetooth or the touchpad always ask first.
- **The request is data.** Makase tokenizes it without special tokens, so typed text cannot open or close a chat turn.
- **Keybindings and settings are rendered by the binary.** There is no raw command target and no raw Lua. A setting is one tagged line in `input.lua` or `looknfeel.lua` with a value the table's range accepts. After writing a line, Makase runs `hyprctl reload` and `hyprctl configerrors`, and removes the line if Hyprland reports anything.
- **The menu is an allowlist too.** Each of the 214 routes is listed in `src/routes.rs`. 167 of them ask first, including every install, removal, update and reset.
- **Undo reads the old value first.** If the old value can't be read or fails the same checks as a new value, the change is recorded as having no automatic undo.
- **A saved plan is not trusted.** `apply` runs every check again, and applies nothing if the plan no longer reads the way the user saw it.
- **The request is not kept.** It reaches the binary on standard input, and neither the saved plan nor the undo history stores it. The state directory is readable by the user alone.
- **Only shipped weights are loaded.** A file in the data directory must match the SHA-256 of a model Makase released.
- **Setup stays in its lane.** It touches `~/.local/bin/makase` only when that path is empty or holds its own link.

The grammar is there for accuracy. The checks after it are there for safety, and they do not depend on the model behaving.

## The model

`makase-135M-Q4_K_M.gguf` is SmolLM2-135M from Hugging Face with every weight fine-tuned on about 496,000 examples. Six runs were averaged into one set of weights, then quantized. It is 105 MB and Apache 2.0. It is on Hugging Face at [thecsguy/makase-GGUF](https://huggingface.co/thecsguy/makase-GGUF), next to the 153 MB LFM2.5-230M fine-tune of 0.3.0 and the 343 MB Qwen3.5-0.8B fine-tune that 0.1 and 0.2 used. `hf/stage` holds the same files, and `hf/upload.sh` publishes them.

Scores are exact matches of the whole reply, through the real binary. The last two columns are the models of 0.3.0 and 0.2.

| Test | Rows | 105 MB | 153 MB | 343 MB |
|---|---|---|---|---|
| Five hand-written tests | 752 | 739 | 739 | 734 |
| Unseen names | 420 | 420 | 420 | 413 |
| Held-out generated rows | 600 | 597 | 597 | 596 |
| Unseen names, second set | 420 | 420 | 420 | 412 |
| Reminders with unseen tasks | 120 | 120 | 120 | 106 |
| Held-out generated rows, second set | 1,200 | 1,190 | 1,194 | 1,188 |

The hand tests are not clean. Their misses shaped the training data over several rounds, and I picked this model from a handful of candidates after seeing scores on the first three rows of the table. The last three tests were written after the last change to the training data and before this model was trained. The 343 MB model never got the larger training set, so its column shows an older release and not what its design can do.

The unseen-names tests are requests built on Debian package names that no training request contains. They check that the model can copy a name it has never seen. The 343 MB model's misses there were all the choice between a desktop app and a terminal program, which nobody can settle from the name alone. The training data since 0.3.0 settles it by rule: a program is a desktop app unless the request says terminal, and the program's desktop entry overrides that on the user's machine.

On an Intel Core Ultra 5 250K Plus with 6 threads, the model reads the full prompt in about 83 ms and writes its reply in about 43 ms. The 153 MB model takes about 77 ms and 56 ms there, and the 343 MB model about 228 ms and 152 ms. A whole `makase ask` on that machine takes 117 to 142 ms, where the 153 MB model takes 157 to 178 ms. The laptop notes below have the times on an i7-1185G7.

### Why this model

0.3.0 shipped the LFM2.5 fine-tune, whose license allows commercial use only below 10 million US dollars of yearly revenue. That is no trouble for a plugin and a real one for shipping inside Omarchy. So 0.3.1 looked for a base under Apache 2.0 that is no larger and no slower, and fine-tuned three on the same rows.

| Base | File | One run, hand tests missed | Reply, per token |
|---|---|---|---|
| SmolLM2-135M | 105 MB | 11 to 18 | 3.6 ms |
| LFM2.5-230M-Base, the model of 0.3.0 | 153 MB | 17 to 22 | 4.6 ms |
| Granite 4.0 350M | 237 MB | 13 | 9.5 ms |

SmolLM2-360M was dropped before its run finished, because its untrained file was both larger and slower than Granite's. Granite is the most accurate of the three after one run. It lost on size and speed, and the binary can still run it. The six-run average of SmolLM2-135M misses 13 hand-written requests, the same as the five-run average of LFM2.5 that 0.3.0 shipped.

Each family marks the turns of a conversation with its own tokens. `src/prompt.rs` and `train/prompt.py` hold three styles and pick one from the model's vocabulary by the same rule: ChatML with an empty `<think>` block for Qwen and LFM2.5, plain ChatML for SmolLM2, which has no `<think>` token, and `<|start_of_role|>` turns for Granite. An earlier model keeps answering during an update, so the binary needs the old style as much as the new one.

`hf/stage/README.md` is the model card, with per-test scores, the known misses, the prompt format and how the data was made.

## Build

```
cargo test                                 # no model needed
cargo build --release --features llama     # the real binary
```

The `llama` feature needs cmake and a C++ compiler. It expects llama.cpp at `vendor/llama.cpp`, or wherever `MAKASE_LLAMA_SRC` points, and links it statically. The binary is 7 to 8 MB and depends on libc only.

`makase setup` puts the model at `~/.local/share/makase/makase.gguf`. `MAKASE_MODEL` points the binary at another file. `makase doctor` checks the result.

`tools/build-release.sh` is the build every release uses. It fetches llama.cpp at the commit in `llama.commit` and refuses a binary that needs a glibc newer than 2.39. It builds for the machine it runs on, and the release workflow runs it on an x86-64 and an aarch64 runner. `tools/model-check.py <binary>` then fetches the model and scores the binary on every test set in `train/`. A build may miss 15 of the hand-written requests, 2 of the app names and 1 of the reminders. Two processor types add the same numbers in a different order, so one request the model is unsure about can come out differently.

| Variable | Meaning |
|---|---|
| `MAKASE_MODEL` | Path to the GGUF file |
| `MAKASE_THREADS` | CPU threads. Default is the number of physical cores, at most 8 |
| `MAKASE_TIMING` | Print token counts and timings to stderr |
| `MAKASE_CPU=native` | At build time, compile for this CPU instead of plain AVX2 on x86-64 or plain ARMv8-A on aarch64 |

`makase propose '<action json>'` plans from an action and skips the model. Use it to test everything after the model.

## Layout

```
src/action.rs    what the model may say
src/policy.rs    the allowlist, risk tiers and undo methods
src/catalog.rs   the machine's own Omarchy command list
src/lists.rs     the command, theme and font lists, kept between requests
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
src/setup.rs     setup: the model download, the key, the command link, the release notice, removal
plugin/          the Omarchy shell plugin: manifest, the text box, the setup service, strings
tools/           the release build, the real-model check, the plugin repository publisher, the plugin checks, the update rehearsal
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
python train/rare.py                   # adds rows with rare app and file names
python train/union.py 21 22 23         # three more builds with other seeds, 8,000 reminders with made-up tasks
makase check train/data/union.jsonl   # every answer must pass the binary's own checks
for seed in 7 1 2 3 4; do
  python train/finetune.py --base SmolLM2-135M --data train/data/union.jsonl --val train/data/val.jsonl --out runs/seed-$seed --epochs 1 --lr 1e-4 --seed $seed
done
python train/finetune.py --base SmolLM2-135M --data train/data/union.jsonl --val train/data/val.jsonl --out runs/fast --epochs 1 --lr 2e-4 --seed 7
python train/soup.py runs/soup runs/seed-7 runs/seed-1 runs/seed-2 runs/seed-3 runs/seed-4 runs/fast
python llama.cpp/convert_hf_to_gguf.py runs/soup/hf --outtype f16 --outfile makase-f16.gguf
llama-quantize makase-f16.gguf makase.gguf Q4_K_M
MAKASE_MODEL=makase.gguf python train/eval.py train/testset5.jsonl path/to/makase
```

One build gives about 121,000 rows. That was enough for the 0.8B model of 0.2 and not for a 230M one, which scored 27 misses on the hand tests where the larger model had 18. Three things closed the gap, and none of them is a bigger model. The 135M model of 0.3.1 is trained on the same rows.

- `union.py` runs `build.py` and `rare.py` again with other random seeds. The same checked requests land among other theme and font lists, join other neighbours and get other names swapped in. It adds 8,000 reminders from `remind.py`, whose tasks are made up, because the checked requests held only 72 different reminder messages. It drops the swapped-in rows that call an unknown program a terminal program when the request has no word for it. The result is 496,240 rows.
- One epoch over those rows, where 0.2 ran three over a quarter as many.
- `soup.py` averages the weights of several runs. For the 135M model that is five runs at learning rate 1e-4 that differ only in their seed, and one at 2e-4. The runs get 98.72% to 98.95% of the validation replies exactly right and the average gets 99.04%.

The learning rate has to fit the base. SmolLM2-135M at 3e-5, the rate LFM2.5 was trained with, got 98.31% on validation and missed 23 of the 1,200 rows of the newest test. At 1e-4 it got 98.91% and missed 8. At 2e-4 and 3e-4 validation fell again, to 98.72% and 98.63%.

The base matters too. On the validation rows a run from LFM2.5-230M-Base got 98.8%, where runs from the instruction-tuned LFM2.5-230M got 98.6% and 98.7% on nearly the same training rows.

`cut.py` and `finetune_cut.py` are what shrank the 0.2 model from 535 MB to 343 MB by cutting its vocabulary to 32,000 tokens. The 230M model kept its full 65,536 tokens and the 135M model keeps its 49,152. Those two scripts, and `names.py`, expect the work directory layout of the training box and take its path from `MAKASE_WORK`.

`train/spec.py` and `train/more.py` say in plain words what each rule, setting and menu entry means, and hold the pools of themes, fonts, apps and sites the examples draw from. `train/plain.py` holds short phrasings written by hand, such as "quieter" and "too bright", because the teacher writes full sentences and people do not. It also writes requests from patterns where a name or number can be anything: a remap of any key, a background by any name, a gap of any size. `build.py` joins two or three requests into one row so the model learns to answer with several lines.

`train/names-a.jsonl`, `names-b.jsonl` and `names-c.jsonl` are 420 requests built on Debian package names that no training request contains. `names.py` wrote them, and they test whether the model can copy a name it has never seen. `names-d.jsonl` is a second set of 420 and `reminders.jsonl` is 120 reminders with tasks no training row has. `fresh.py` wrote those two after the last change to the training data, so no model was tuned or picked on them.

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
- Through 0.3.0 the running shell kept the old QML after `omarchy plugin update` until `omarchy restart shell`. With the QML in a hashed folder, two updates in a row each loaded the new service at once and the new text box the next time it opened, with no restart. A first attempt with hashed file names in the plugin's own folder failed with "File name case mismatch".
- The update from 0.2.1 to 0.3.0 with `omarchy plugin update --yes`, from a local copy of the plugin repository whose default branch was the release candidate. The old 343 MB model answered two requests right after the update. The first took 3.9 seconds, because the old file had no stamp yet and was hashed once, and the second took 1 second. The service then fetched the new model. Its `curl` started with 458,752 bytes already on disk, so an earlier attempt had been cut off, most likely by the plugin reload. It resumed from there and left no partial file.
- After that update the state directory was 0700 and the undo history 0600, and the 9 requests that 0.2 had stored in the history were gone.
- With the new text box loaded, the process list showed `makase ask` and no request text. Before the shell restart, the old text box still passed the request as an argument, and the new binary answered it.
- Plan, apply and a typed "undo that" through the text box. Enter followed by Escape with no gap still applied the change.
- 0.3.0 against a build of 0.3.1 with the same model, in one session. Six requests took 635 to 852 ms on 0.3.0 and 232 to 397 ms on 0.3.1. Of the 0.3.1 time, the kept lists took 2 to 4 ms, loading the model 129 to 146 ms and the model itself 78 to 120 ms. Asking Omarchy for its three lists takes about 420 ms there.
- A new theme folder and a new font folder each made the next request ask Omarchy again, and so did removing them. The kept lists matched what Omarchy printed.
- With the model file pushed out of memory, a request took 751 ms on 0.3.0 and 324 ms on 0.3.1. `makase warm` took 77 ms then, and the request after it 240 ms.
- `makase setup --auto` with nothing kept and nothing in memory took 912 ms and left the lists and the prompt state, and the request after it took 246 ms.
- The update from 0.3.0 to a build of 0.3.1 with `omarchy plugin update --yes` and no shell restart. The 153 MB model answered a request right after the update. The 105 MB model was on disk with its checksum 7.3 seconds after the update started. `makase doctor` passed and `omarchy plugin validate` accepted the plugin. Opening the text box by command started `makase warm`, which only the 0.3.1 text box does.
- 0.3.0 against 0.3.1 with its own model, in one session. Six requests took 550 to 845 ms on 0.3.0 and 152 to 289 ms on 0.3.1. Of the 0.3.1 time, the kept lists took 2 to 4 ms, loading the model 73 to 80 ms and the model itself 57 to 169 ms. With the model file pushed out of memory a request took 237 ms. `makase warm` took 99 ms then, and the request after it 153 ms.
- The release notice. With a test tag above the running version, a request started the look and one desktop notification named the release and the update command.
- With the 153 MB model, six requests took 676 to 911 ms each, and 1.3 seconds for a keybinding. The prompt took 26 to 41 ms with the cached prefix and the reply 47 to 182 ms. The rest of each run is starting the process, loading the model, and three `omarchy` calls for the command, theme and font lists.

- The aarch64 build of 0.3.2 on GitHub's ARM runner, with the real model. It missed 13 of the 752 hand-written requests, the same 13 as the x86-64 build, 1 of the 840 app name requests and none of the 120 reminders. Under an emulated Cortex-A72, which has nothing beyond ARMv8.0, it gave the same three answers as on the runner. With no saved prompt state a request took 623 ms to read the prompt and 86 ms to write the reply there, against 398 ms and 103 ms for the x86-64 build on GitHub's x86-64 runner. The two runners have different CPUs, so this says little about a laptop.
- The update from 0.3.1 to 0.3.2 on the laptop, with `omarchy plugin update --yes` and no shell restart. `bin/makase` was the start script afterwards and `bin/x86_64/makase` had the checksum of the release's binary. `makase --version` said 0.3.2 by the script's path, through the `~/.local/bin/makase` link and from PATH, and a failing subcommand kept its exit status. The update left the model file alone, setup left the link alone, and `makase updates check` found the plugin folder from the new place. Six requests took 189 to 531 ms on 0.3.1 and 196 to 455 ms on 0.3.2 in the same session, so the script costs nothing that shows.
- A request typed into the 0.3.2 text box with the session unlocked. The bar moved, and a typed "undo that" put it back. The processes seen were `bin/x86_64/makase ask` and `bin/x86_64/makase apply`, with no request text on the command line.

## Not checked yet

1. The aarch64 build on an ARM Omarchy desktop. CI covers the binary and the model on ARM Linux. The text box, the key and the settings code are the same on both processor types, and nobody has run them on ARM.
2. A physical press of `SUPER + CTRL + M`. The test opened the box through the shell's own command, because a synthetic key press does not trigger Hyprland bindings. The binding line is in place and Hyprland lists it.
3. `install.sh`, the source build path, on a real desktop.
4. The text box when the desktop changes between the plan and Enter. `tools/update-rehearsal.sh` checks that `apply` stops and returns the new plan. Nobody has looked at the box showing it on a real desktop.
5. Every setting line, key remap, window action, menu entry and autostart line on a real Hyprland. Three were applied and undone on the laptop. The rest are written from the 0.56 and Omarchy 4.5 sources and tested against a fake.
6. What `omarchy toggle bar on` does. It sets a flag named `bar-off`, so Makase only uses the plain toggle for now.
7. Omarchy releases other than 4.5.0. `makase doctor` lists any rule the installed release lacks, and those rules are left out of the grammar.

## Not built yet

- Monitor resolution, rotation and refresh rate, cursor and icon themes, and a night light temperature. Makase hands these off.
- Keybindings that run a shell command or type text.
- Follow-up turns. After a question, the user types the full request again.
- An AUR package.
- A build for x86-64 CPUs without AVX2.
