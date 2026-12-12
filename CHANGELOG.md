# Changelog

## 0.4.2

A first try at Omarchy A, the port of Omarchy to Apple tablets and phones, written by Tom Ballard. Nothing changes on any other Omarchy.

- Omarchy A's `omarchy` cannot list its commands. When it answers with its own refusal, and only then, Makase reads the list from the `omarchy-*` programs the port installs. Scripts marked hidden or as needing sudo stay off the list. `makase doctor` says when the list was read this way.
- On an Omarchy with `omarchy theme color-set`, which is Omarchy A, `/colors` shows the colors of the theme in use, `/color <name> <color>` sets one and `/reset` puts the theme's own back. "Make the background #0d1117" and "change the accent color to purple" plan the same changes with no model. Undo restores the old color, and after a reset every color the reset replaced.
- The model, its grammar and the training rows do not know these colors, and the planner refuses them on an Omarchy without the command.
- This has run against a stand-in for the port, in `tools/omarchy-a-rehearsal.sh`, and on no device. The released Omarchy A does not route the theme commands yet. They are in a change proposed to the port, and a rename there would leave the colors off until Makase follows.

The model is the one from 0.4.0, so an update downloads nothing.

## 0.4.1

Slash commands, written by Tom Ballard.

- A request that starts with a slash is a command and never reaches the model. `/themes`, `/fonts` and `/settings` list the installed themes, the installed fonts and the settings Makase can change. `/theme <name>` and `/font <name>` plan a switch to one. `/undo` reverses the last change, and `/help` lists the commands.
- `/theme` and `/font` build the same action the model would have written, and it goes through the same planner and policy. A theme can be named as `Tokyo Night`, as `tokyo-night` or with one typing slip. A name that is not installed plans nothing.
- The commands work in the text box's session and in `makase ask`, and `makase ask` answers them before it looks for a model, so they work while the model downloads.
- A session refuses `/undo` as it refuses "undo that". Undo stays a process of its own.
- Nobody has typed a slash command into the text box on a real desktop yet. The unit tests and `tools/update-rehearsal.sh` cover the binary's side, and the box shows a listing the way it shows a question.

The model is the one from 0.4.0, so an update downloads nothing.

## 0.4.0

A 64 MB model that answers in a third of the time, a text box that shows the plan while you type, and theme names that need no model.

- The model writes a compact reply: `C bar position bottom` where it wrote `["bar","position","bottom"]`. A reply is 6.7 tokens long on average where it was 13.0, and each token is one pass through the model. The binary reads `makase.wire_version` from the model file and still reads JSON replies, so the model of 0.3.2 keeps answering after an update until the new one has downloaded.
- The model's vocabulary is cut from 49,152 tokens to the 6,144 Makase uses, and every weight is stored in 4 bits. The file is 64 MB where the last one was 105 MB. It is a new file in a repository of its own, [thecsguy/makase-v2-GGUF](https://huggingface.co/thecsguy/makase-v2-GGUF), because a binary before 0.4 cannot read its replies.
- The text box keeps one `makase session` process while it is open. The model, the saved prompt state and the grammar are loaded once, and each request after that costs only its own words and the reply. Requests still go in on standard input and never on a command line. A session only plans. Enter still starts `makase apply` as a process of its own, which outlives the box.
- The plan appears while you type, 150 ms after the last key. Enter applies it at once when it is for the exact text in the box, has been on screen for 400 ms and is not a keybinding, a shutdown or another change of the `confirm` tier. In every other case Enter asks first and a second Enter applies, as before.
- A request that is only the name of an installed theme or font, such as "tokyo night" or "set the font to Hack Nerd Font", is answered without the model, in 5 to 12 ms on the test laptop. `MAKASE_FAST=off` turns that off.
- On the build machine a request takes 48 ms as a process of its own, where 0.3.2 took 135 ms, and 26 ms in the text box's session. On a laptop with an i7-1185G7 it takes 76 ms where 0.3.2 took 164 ms, and 29 to 90 ms in a session. The process peaks at 88 MB of memory where 0.3.2 peaked at 228 MB.
- The 0.4 binary and its model miss 8 of the 752 hand-written test requests, where 0.3.2 missed 13. They miss none of the 840 requests with app names the model never saw, none of the 120 reminders, and 9 of the 1,200 newest held-out rows where 0.3.2 missed 10. The model was picked after seeing all of these, so read them as a check against getting worse and not as a clean test.
- On GitHub's ARM runner the aarch64 binary misses 10 of the 752 hand-written requests, two more than the x86-64 one, and none of the app names or reminders.
- Nobody has typed into the new text box on a real desktop yet, and the update from 0.3.2 has run only as a rehearsal on the build machine. The test laptop was offline when this went out. `tools/check-plugin.py` reads the Enter rules out of the QML, the rehearsal drives the session, and the box loaded on the laptop in an earlier trial. If Enter applies something you did not expect, or the plan does not show while you type, please open an issue with the output of `makase doctor`.

Also:

- "bind super+k to kagi" binds the Kagi web app, where the model sometimes wrote a program called `kagi`. A binding that names one of the 162 known web apps as a program becomes the web app when the machine has no program of that name. Five of the hand-written misses of the model were of this kind.
- A program is bound as a terminal program only when the request has a word for a terminal or the program is one of 128 known ones, such as `btop`. The training data has followed that rule since 0.3.0 and the model still guessed on names it had never seen, so the binary now holds the reply to it.
- The context holds 512 tokens where it held 4,096, and grows for a prompt that needs more.
- Release builds leave out llama.cpp's repack of 4-bit weights. For a model that is 4-bit throughout it cost 56 MB and about 16 ms on every start, and saved 2 to 7 ms per request in a session. `MAKASE_REPACK=on` at build time brings it back.
- `tools/bench.py <binary>` times `makase ask` and `makase session` over the same requests and reports the peak memory.
- `tools/update-rehearsal.sh` covers the session and the requests that need no model, and can run twice in one build folder.
- New training steps: `train/cut_vocab.py` cuts the vocabulary, `train/soup.py --greedy` picks the runs to average, and `train/to_gguf.py` writes the reply form into the model file.
- `train/prune_student.py`, `train/cache_logits.py` and `train/distill.py` cut a 19M model out of the 135M one and train it on the larger model's odds. It answers in 5 ms in a session and is not shipped, because it misses 23 of the 752 hand-written requests and 42 of the 120 reminders. `docs/design.md` has the numbers.

## 0.3.2

A build for 64-bit ARM.

- Makase now runs on aarch64. Omarchy runs on ARM machines, and until now the plugin carried one x86-64 binary. The plugin folder now holds a binary for each processor type, at `bin/x86_64/makase` and `bin/aarch64/makase`. `bin/makase` is a 30-line sh script that reads the processor type and starts the right one. Installing and updating work as before, and the text box and the model are the ones from 0.3.1.
- The ARM binary is built for plain ARMv8-A, so it needs nothing a 64-bit ARM CPU lacks. The release workflow runs it under an emulated Cortex-A72, the CPU of a Raspberry Pi 4, and compares its answers with the ones from the build machine.
- On GitHub's ARM runner the binary misses the same 13 of the 752 hand-written test requests as the x86-64 one, 1 of the 840 requests with app names it never saw, where x86-64 misses none, and none of the 120 reminders.
- Nobody has run this build on an ARM Omarchy desktop yet. CI tests the binary and the model on ARM Linux, and the text box, the key and the settings code are the same for both processor types. If you have an ARM machine, `makase doctor` is the first thing to run, and an issue with its output helps.
- Each release now attaches `makase-aarch64-linux` beside `makase-x86_64-linux`, both with a checksum file and a signed record of where they were built.

Also:

- The release workflow scores both binaries with the real model on all 1,712 test requests in `train/` before it publishes. `tools/model-check.py <binary>` runs the same check on your machine.
- Without `MAKASE_CPU=native`, an ARM build no longer depends on the CPU of the machine that builds it.
- `tools/publish-plugin.sh --candidate <version> <branch>` commits a candidate on top of another branch. This is the first plugin release that follows 0.3.0 for most people, so the plugin repository gets 0.3.1 and 0.3.2 together.

## 0.3.1

An Apache 2.0 model that is smaller and faster again, requests that no longer wait on Omarchy, and an update that needs no shell restart.

- The model is now a fine-tune of SmolLM2-135M, under Apache 2.0. The model of 0.3.0 came under the LFM Open License, which licenses commercial use only below 10 million US dollars of yearly revenue. That stood in the way of shipping Makase inside Omarchy. The new file is 105 MB where the last one was 153 MB. It misses the same 13 of the 752 hand-written test requests, and 10 of the 1,200 newest held-out rows where the last one missed 6. [The model card](https://huggingface.co/thecsguy/makase-GGUF) has every score.
- Makase keeps Omarchy's command, theme and font lists between requests. Asking Omarchy for them took about 420 ms of every request on the test laptop. Now a request looks at the names, sizes and dates of the files those lists come from, and asks again only when one has changed. A new theme or font is seen on the next request. `makase apply` still asks Omarchy before it runs anything.
- On the test laptop, six requests took 550 to 845 ms each on 0.3.0 and 152 to 289 ms on 0.3.1. The slowest of the six is a keybinding, which has the longest reply.
- The first request after login is as fast as the rest. The background service reads the lists and runs the model once, which leaves the model file in memory and the fixed part of the prompt saved. Opening the text box starts `makase warm`, which reads the model back into memory while you type.
- `omarchy plugin update` no longer needs `omarchy restart shell` after it. The running shell kept the old text box, because it remembers every folder it has loaded QML from. The plugin now publishes its QML in a folder named after a hash of the files, so a release that changes them brings a folder the shell has not seen.
- The binary reads from a model's vocabulary how it marks the turns of a conversation. The models of 0.1 to 0.3.0 keep answering after an update until the new one has downloaded, and each gets the prompt it was trained with.

Also:

- `MAKASE_TIMING=1 makase ask ...` prints a second line with the time spent on the lists, on loading the model, on the model and on the plan.
- Two requests at the same moment no longer write the saved prompt state through one temporary file.
- `train/prompt.py` and `train/finetune.py` train SmolLM2 and Granite 4.0 as well as the earlier bases.

## 0.3.0

A smaller and faster model, an update that never leaves you without one, and a notice when a release is out.

- The model is now a fine-tune of LFM2.5-230M-Base. It is 153 MB where the old one was 343 MB, and on the test machine it reads the prompt and writes the reply in about 140 ms where the old one took about 380. It misses 13 of the 752 hand-written test requests where the old one missed 18. [The model card](https://huggingface.co/thecsguy/makase-GGUF) has every score and how to read them.
- The new weights come under the LFM Open License v1.0, which licenses commercial use only below 10 million US dollars of yearly revenue. The old model was Apache 2.0. The code is still MIT.
- After an update, the model you already have keeps answering until the new one has downloaded and passed its checksum. The download runs in the background and survives closing the text box.
- Makase tells you when a newer release is out. `omarchy update` does not update plugins, so until now nobody was told. Once a day Makase reads the release tags of the plugin's repository with `git ls-remote` and sends one desktop notification per release. `makase updates` shows what it knows, `makase updates check` looks now, and `makase updates off` stops the daily look. People on 0.2 get no notice of this release, because the notice arrives with it.
- An update that ships a new model of the same size as the old one is now noticed. Setup records the model's SHA-256 beside it and compares that with the hash in the build. Before, only the size was compared, and two models of the same design are the same size to the byte.
- A cut-off download of one model is no longer continued with the bytes of another. The partial file carries the model's hash in its name.
- "undo that", "revert" and a few more phrasings reverse the last change. Thanks to Tom Ballard for these, for making cross builds use a named C++ compiler, and for the icon template in `media/` ([#1](https://github.com/itsthecsguy/makase/pull/1), [#2](https://github.com/itsthecsguy/makase/pull/2)).

Five changes come from the Omarchy plugin marketplace's security review of 0.2.1.

- The text box sends your request to the binary on standard input. Before, it was a command-line argument, which other users of the machine could read in the process list.
- The undo history no longer stores the request. Setup takes out the requests that older releases stored, and closes the state directory, the history and the plan waiting for Enter to everyone but you.
- Setup replaces or removes `~/.local/bin/makase` only when the link there is its own. A link to another program stays, unless you run `makase setup --link`.
- A model file is loaded only when it matches the SHA-256 of a model Makase shipped. The result is remembered with the file's size and modification time, so a file swapped in later is hashed again. The download may fetch what is left of the model's size and no more, over HTTPS only, and stops after an hour.
- If the desktop changed between the plan and Enter, `makase apply` shows the plan as it stands now and waits for another Enter. Before, it rebuilt the plan and applied it unseen.

Also:

- `makase setup --remove` deletes the hash stamp and any partial download.
- `train/` has the scripts that built the new model, and two tests written after its training data was final.
- `tools/update-rehearsal.sh` replays an update end to end on a Linux machine.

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
