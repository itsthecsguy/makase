---
license: other
license_name: lfm1.0
license_link: LICENSE
base_model: LiquidAI/LFM2.5-230M-Base
language:
  - en
pipeline_tag: text-generation
tags:
  - gguf
  - llama.cpp
  - omarchy
  - hyprland
  - linux-desktop
---

# Makase 230M

The model inside [Makase](https://github.com/itsthecsguy/makase), a text box for the Omarchy desktop. You type what you want changed, and the model turns it into one to three actions from a fixed list.

```
omarchy plugin add https://github.com/itsthecsguy/omarchy-makase --enable
```

That one command installs Makase and downloads this model. You do not need to fetch the file yourself.

```
move the bar to the bottom           ->  ["bar","position","bottom"]
tokyo night                          ->  ["theme","set","Tokyo Night"]
remind me in 10 min to call mom      ->  ["reminder","10","call mom"]
super shift y opens youtube          ->  {"bind":"SUPER + SHIFT + Y","label":"YouTube","webapp":"https://youtube.com"}
increase the mouse speed by 50%      ->  {"set":"input.sensitivity","to":"up 50%"}
change the background to sunset.jpg  ->  ["theme","bg","set","sunset.jpg"]
let ctrl-a go to beginning of line   ->  {"bind":"CTRL + A","key":"HOME"}
```

It is [LFM2.5-230M-Base](https://huggingface.co/LiquidAI/LFM2.5-230M-Base) from Liquid AI with every weight fine-tuned on about 496,000 examples. Five such runs were averaged into one set of weights and quantized to Q4_K_M. The file is 153 MB and runs on a CPU.

| File | Size | What it is |
|---|---|---|
| `makase-230M-Q4_K_M.gguf` | 153 MB | The current model, from Makase 0.3. `makase setup` downloads this one |
| `makase-0.8B-32k-Q4_K_M.gguf` | 343 MB | The model of Makase 0.1 and 0.2, a Qwen3.5-0.8B fine-tune with a cut vocabulary |
| `makase-0.8B-Q4_K_M.gguf` | 535 MB | That model before the vocabulary cut, kept for comparison |

Each Makase release downloads one file at one pinned revision of this repository, so the older files stay here.

This is not a chat model. It answers any input with one to three short lines, and it was only ever trained to do that.

## What it says

One action per line, in one of these forms.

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
{"handoff":"Makase has no command for that."}
```

A list is the words of an `omarchy` command. A `bind` names its keys and one target: something to open, a key to press, one of 58 window actions, or an allowlisted command. `set` changes one of 61 settings to an exact value, a relative change or its default. `start` launches a program at login. An `ask` means the request left out a detail, and the question is one of 27 fixed sentences. A `handoff` means the request is real but outside what Makase does, and the reason is one of 8.

A request can hold up to three changes, and the reply then has one line per change. A question or a handoff is always the whole reply. Four or more changes get the handoff "Makase makes up to three changes at a time."

The model covers 62 `omarchy` command rules, 214 entries of the Omarchy menu and 61 Hyprland and desktop settings. That is themes, fonts, backgrounds, bar and dock, gaps, borders, corners, opacity, pointer and touchpad behavior, key repeat, keyboard layouts, Caps Lock swaps, idle times, the clock format, volume, brightness, night light, Bluetooth, power profiles, reminders, default apps, screenshots, installing or removing a listed app, and lock, log out, restart and shut down.

## Prompt

The `makase` binary builds this exact text. The theme and font lists come from the machine, so the model picks from what is installed.

```
<|im_start|>system
You are Makase, the command box of an Omarchy desktop. Reply with one JSON action.
Themes: Catppuccin, Gruvbox, Nord, Tokyo Night
Fonts: Adwaita Mono, JetBrainsMono Nerd Font<|im_end|>
<|im_start|>user
move the bar to the bottom<|im_end|>
<|im_start|>assistant
<think>

</think>

```

The empty `<think>` block is a leftover of the Qwen model this prompt was first written for. Both models were trained with it, so one binary can run either.

The binary decodes under a grammar built from its allowlist, the installed themes and fonts, and the words of the request. For a keybinding, an autostart entry or a dock pin, the app name must be a word the user typed. A web address typed in the request must come back as typed, and a reminder's message must be a run of the request's words. Every score below was measured with that grammar on. Without it the model can misspell names it has never seen.

## Scores

Scored through the real binary at Q4_K_M. A row counts only if the whole reply matches. The last column is the model Makase 0.2 shipped.

| Test | Rows | 153 MB | 343 MB |
|---|---|---|---|
| Fifth hand-written set | 140 | 99.3% | 98.6% |
| Fourth | 131 | 99.2% | 98.5% |
| Third | 114 | 95.6% | 94.7% |
| Second | 176 | 98.9% | 98.3% |
| First | 191 | 97.9% | 97.4% |
| All five | 752 | 739 right | 734 right |
| Unseen names | 420 | 100% | 98.3% |
| Held-out generated rows | 600 | 99.5% | 99.3% |
| Unseen names, second set | 420 | 100% | 98.1% |
| Reminders with unseen tasks | 120 | 100% | 88.3% |
| Held-out generated rows, second set | 1,200 | 99.5% | 99.0% |

Read these with four things in mind.

- No request from any test is in the training data of either model.
- The hand-written sets shaped the training data over several rounds, back when the 343 MB model was built. I read the misses and wrote training rows for the same kinds of request. Both models inherit that, so those rows read high.
- I picked this model from a handful of candidates after seeing their scores on the first eight rows of the table. The last three tests were written after the last change to the training data, and no candidate was picked on them.
- The 343 MB model never got the larger training set described below. The table compares two releases, not two model designs. The reminder test shows it most: it was written to check a weakness that the new training rows were written to fix.

The unseen-names tests are requests built on Debian package names that no training request contains, such as "pin spamoracle to the dock". They check that the model can copy a name it has never seen.

### Where it goes wrong

These are the 13 misses on the hand-written sets.

- A site it was never shown comes back as an app. "bind super+k to kagi" launches `kagi`, and "super+c opens claude" launches `claude`.
- A shortcut to an unknown program is planned as a desktop app unless the request says terminal. `zellij` came back that way. `impression` went the other way and came back as a terminal program.
- "super ctrl left opens app.plausible.io as a web app" bound the key to the Apps menu.
- "bind super e to eyedropper" bound the key to the color picker entry of the menu.
- "bind super+k to run ~/scripts/sync.sh" should be refused. The model bound the key to `code`.
- "font size 40" is out of range and should get a question. The model set 20.
- "set the resolution to 4k" should be refused. The model set the monitor scaling to 4.
- A bare "window transparency" should get a question. The model picks a value.
- "switch themes" opened the theme menu, where the test wants the question "Which theme?".
- "reboot this thing" got the question "Restart what?".
- "get me docker" opened the Docker databases entry of the install menu, not the package installer.

The binary shows a plan before anything changes, and it checks every reply against its allowlist again, so a wrong reply is a wrong suggestion and not a wrong command run behind your back.

## Speed

On an Intel Core Ultra 5 250K Plus with 6 threads, reading the full prompt takes about 78 ms and writing the reply about 62 ms. The 343 MB model takes about 228 ms and 152 ms on the same machine. The binary keeps the evaluated system prompt in a small state file, so a later request only pays for its own tokens.

## Training

The data comes from a larger model working backwards. For each of 3,219 items, the teacher wrote requests a person might type, in 16 styles. An item is a command with its value, a setting, a keybinding, a menu entry, a question topic or a refusal topic. Then the teacher had to pick each request's item back out of a line-up of near misses, and a request it could not place was dropped.

- Teacher: Qwen4-35B-A3B at Q4_K_M, on one RTX 5090.
- 65,130 requests written, 58,644 kept after the line-up.
- About 10,800 requests written by hand or from hand-written patterns. Some are short, such as "quieter" and "too bright", because the teacher writes full sentences and people do not. The patterns cover names and numbers that can be anything: a remap of any key, a background by any name, a gap of any size.
- Keybinding requests copied with the app or site swapped for another name, so the model learns to copy the name in front of it.
- Rows where the theme or font asked for is missing from the lists, answered with a handoff.
- Rows that join two or three requests into one, answered with one line each, and rows that join four or five, answered with the handoff.
- Every row has its own random theme and font lists.

One pass of that gives about 121,000 rows, which is what the 343 MB model was trained on. This model is smaller and needed more.

- The build ran three more times with other random seeds. The same checked requests land among other theme and font lists, join other neighbours and get other names swapped in.
- 8,000 reminders were added whose task is made up from a verb and a noun, a person or a package name. The checked requests held only 72 different reminder messages, and the model had learned those instead of the rule.
- 1,449 rows were dropped. They bound a key to a made-up program as a terminal program, with no word in the request that says terminal. They taught the model to guess.
- Names and requests from the tests were kept out of all of it.

The result is 496,240 training rows and 5,324 validation rows.

Fine-tuning ran 1 epoch over every weight in float32, with batch size 32, learning rate 3e-5, 5% warmup, and loss on the reply tokens only. One run takes about 20 minutes on the RTX 5090. Five runs differ only in their random seed, and their weights were averaged. On the validation rows the five runs get 98.8% to 98.9% of replies exactly right and their average gets 99.1%. llama.cpp did the conversion and the Q4_K_M quantization. The vocabulary is the base model's 65,536 tokens, uncut.

The scripts are in [`train/`](https://github.com/itsthecsguy/makase/tree/main/train) of the source repository.

## Use

Install the plugin on Omarchy 4.5 or newer:

```
omarchy plugin add https://github.com/itsthecsguy/omarchy-makase --enable
```

It binds `SUPER + CTRL + M`, downloads `makase-230M-Q4_K_M.gguf` to `~/.local/share/makase/makase.gguf` and checks its SHA-256. Press the key, type a request and press Enter. The source, the tests and the training code are at [github.com/itsthecsguy/makase](https://github.com/itsthecsguy/makase).

To use a file you placed by hand, point `MAKASE_MODEL` at it and run `makase doctor`. Makase only loads a file from `~/.local/share/makase` when it matches the checksum of a model it shipped.

## Limits

- English only.
- Trained on the commands of Omarchy 4.5.0 and the settings of Hyprland 0.56.
- Up to three changes per request. Follow-up turns are not supported.
- It needs the `makase` binary and its grammar. On its own it is a small model with a narrow habit.

## License

`makase-230M-Q4_K_M.gguf` is a modified copy of LiquidAI/LFM2.5-230M-Base. I fine-tuned every weight, averaged five runs and quantized the result. It comes under the [LFM Open License v1.0](LICENSE), the license of the base model. That license lets you use, change and share the model. It licenses commercial use only to a person or company with less than 10 million US dollars of yearly revenue. Read the text before you build a product on it, because this paragraph is a summary and the license is what counts.

The two `makase-0.8B` files are Apache 2.0, like their Qwen3.5-0.8B base. That text is in [LICENSE-APACHE-2.0](LICENSE-APACHE-2.0).

The Makase code is MIT.
