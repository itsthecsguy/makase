---
license: apache-2.0
base_model: HuggingFaceTB/SmolLM2-135M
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

# Makase 135M

The model inside [Makase](https://github.com/itsthecsguy/makase), a text box for the Omarchy desktop. You type what you want changed, and the model turns it into one to three actions from a fixed list.

These are the models of Makase 0.1 to 0.3.2. Makase 0.4 uses a 64 MB model at [thecsguy/makase-v2-GGUF](https://huggingface.co/thecsguy/makase-v2-GGUF), which writes a shorter reply that an older binary cannot read. The files here stay where they are, because every released build downloads the revision it names.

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

It is [SmolLM2-135M](https://huggingface.co/HuggingFaceTB/SmolLM2-135M) from Hugging Face with every weight fine-tuned on about 496,000 examples. Six such runs were averaged into one set of weights and quantized to Q4_K_M. The file is 105 MB, runs on a CPU and is Apache 2.0.

| File | Size | License | What it is |
|---|---|---|---|
| `makase-135M-Q4_K_M.gguf` | 105 MB | Apache 2.0 | The current model, from Makase 0.3.1. `makase setup` downloads this one |
| `makase-230M-Q4_K_M.gguf` | 153 MB | LFM Open License v1.0 | The model of Makase 0.3.0, an LFM2.5-230M-Base fine-tune |
| `makase-0.8B-32k-Q4_K_M.gguf` | 343 MB | Apache 2.0 | The model of Makase 0.1 and 0.2, a Qwen3.5-0.8B fine-tune with a cut vocabulary |
| `makase-0.8B-Q4_K_M.gguf` | 535 MB | Apache 2.0 | That model before the vocabulary cut, kept for comparison |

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
```

The reply ends with `<|im_end|>`. The two older models were trained with an empty `<think>` block after the last line. SmolLM2 has no `<think>` token, so this one was trained without it. The binary reads from a model's vocabulary which of the two forms it takes, so one binary runs all three.

The binary decodes under a grammar built from its allowlist, the installed themes and fonts, and the words of the request. For a keybinding, an autostart entry or a dock pin, the app name must be a word the user typed. A web address typed in the request must come back as typed, and a reminder's message must be a run of the request's words. Every score below was measured with that grammar on. Without it the model can misspell names it has never seen.

## Scores

Scored through the real binary at Q4_K_M. A row counts only if the whole reply matches. The last two columns are the models Makase 0.3.0 and 0.2 shipped.

| Test | Rows | 105 MB | 153 MB | 343 MB |
|---|---|---|---|---|
| Fifth hand-written set | 140 | 100% | 99.3% | 98.6% |
| Fourth | 131 | 97.7% | 99.2% | 98.5% |
| Third | 114 | 97.4% | 95.6% | 94.7% |
| Second | 176 | 98.9% | 98.9% | 98.3% |
| First | 191 | 97.4% | 97.9% | 97.4% |
| All five | 752 | 739 right | 739 right | 734 right |
| Unseen names | 420 | 100% | 100% | 98.3% |
| Held-out generated rows | 600 | 99.5% | 99.5% | 99.3% |
| Unseen names, second set | 420 | 100% | 100% | 98.1% |
| Reminders with unseen tasks | 120 | 100% | 100% | 88.3% |
| Held-out generated rows, second set | 1,200 | 99.2% | 99.5% | 99.0% |

Read these with four things in mind.

- No request from any test is in the training data of any of the three models.
- The hand-written sets shaped the training data over several rounds, back when the 343 MB model was built. I read the misses and wrote training rows for the same kinds of request. All three models inherit that, so those rows read high.
- I picked this model from a handful of candidates. The learning rate was chosen on validation rows, and the average of six runs over an average of five on the first eight rows of the table, where it missed 13 hand-written requests and the other 14. The last three tests were written before any of this model's training, after the last change to the training data. I saw their scores for the candidates along the way and did not pick on them.
- The 343 MB model never got the larger training set described below, so its column shows an older release and not what its design can do. The 105 MB and 153 MB models were trained on the same rows. Between those two, this one gives up 4 rows in 1,200 on the last test and is a third smaller.

The unseen-names tests are requests built on Debian package names that no training request contains, such as "pin spamoracle to the dock". They check that the model can copy a name it has never seen.

### Where it goes wrong

These are the 13 misses on the hand-written sets.

- A site it was never shown comes back as an app. "bind super+k to kagi" launches `kagi`, and Notion, Linear and Claude went the same way.
- A shortcut to an unknown program is planned as a desktop app unless the request says terminal. `zellij` came back that way.
- "tokio night theme" got "That theme is not installed." The misspelled name was one letter off Tokyo Night.
- "bind super e to eyedropper" bound the key to the color picker entry of the menu.
- "bind super+k to run ~/scripts/sync.sh" should be refused. The model bound the key to `code`.
- "set the gap between windows to 10 pixels" set the gap at the screen edge as well.
- "mute, lock, hide the bar and turn on the night light" is four changes and should get the handoff. The model started on them.
- "another layout" got "Which keyboard layout?", where the test wants the window layouts offered.
- "reboot this thing" got the question "Restart what?".
- "get me docker" opened the Docker databases entry of the install menu, not the package installer.

The binary shows a plan before anything changes, and it checks every reply against its allowlist again, so a wrong reply is a wrong suggestion and not a wrong command run behind your back.

## Speed

On an Intel Core Ultra 5 250K Plus with 6 threads, reading the full prompt takes about 83 ms and writing the reply about 43 ms. The 153 MB model takes about 77 ms and 56 ms on the same machine, and the 343 MB model about 228 ms and 152 ms. The binary keeps the evaluated system prompt in a small state file, so a later request only pays for its own tokens.

A whole request there, from starting the binary to the plan, takes 117 to 142 ms with this model and 157 to 178 ms with the 153 MB one. Loading the file is 61 ms of that, against 87 ms. A keybinding has a longer reply and takes 183 ms and 246 ms.

## Training

The data comes from a larger model working backwards. For each of 3,219 items, the teacher wrote requests a person might type, in 16 styles. An item is a command with its value, a setting, a keybinding, a menu entry, a question topic or a refusal topic. Then the teacher had to pick each request's item back out of a line-up of near misses, and a request it could not place was dropped.

- Teacher: Qwen4-35B-A3B at Q4_K_M, on one RTX 5090.
- 65,130 requests written, 58,644 kept after the line-up.
- About 10,800 requests written by hand or from hand-written patterns. Some are short, such as "quieter" and "too bright", because the teacher writes full sentences and people do not. The patterns cover names and numbers that can be anything: a remap of any key, a background by any name, a gap of any size.
- Keybinding requests copied with the app or site swapped for another name, so the model learns to copy the name in front of it.
- Rows where the theme or font asked for is missing from the lists, answered with a handoff.
- Rows that join two or three requests into one, answered with one line each, and rows that join four or five, answered with the handoff.
- Every row has its own random theme and font lists.

One pass of that gives about 121,000 rows, which is what the 343 MB model was trained on. The two smaller models needed more, and both were trained on the same larger set.

- The build ran three more times with other random seeds. The same checked requests land among other theme and font lists, join other neighbours and get other names swapped in.
- 8,000 reminders were added whose task is made up from a verb and a noun, a person or a package name. The checked requests held only 72 different reminder messages, and the model had learned those instead of the rule.
- 1,449 rows were dropped. They bound a key to a made-up program as a terminal program, with no word in the request that says terminal. They taught the model to guess.
- Names and requests from the tests were kept out of all of it.

The result is 496,240 training rows and 5,324 validation rows.

Fine-tuning ran 1 epoch over every weight in float32, with batch size 32, 5% warmup, and loss on the reply tokens only. Five runs used learning rate 1e-4 and differ only in their random seed. A sixth used 2e-4. Three runs at once take about an hour on the RTX 5090. On the validation rows the six runs get 98.72% to 98.95% of replies exactly right and their average gets 99.04%. llama.cpp did the conversion and the Q4_K_M quantization. The vocabulary is the base model's 49,152 tokens, uncut.

The learning rate matters more for this base than for the last one. At 3e-5, the rate the 153 MB model was trained with, a run got 98.31% on validation and missed 23 of the 1,200 rows of the last test. At 1e-4 it got 98.91% and missed 8.

I also fine-tuned Granite 4.0 350M from IBM, which is Apache 2.0 too. One run of it missed 13 hand-written requests, as few as this model's six-run average. Its file is 237 MB and it writes a reply about two and a half times slower, so the smaller model went out.

The scripts are in [`train/`](https://github.com/itsthecsguy/makase/tree/main/train) of the source repository.

## Use

Install the plugin on Omarchy 4.5 or newer:

```
omarchy plugin add https://github.com/itsthecsguy/omarchy-makase --enable
```

It binds `SUPER + CTRL + M`, downloads `makase-135M-Q4_K_M.gguf` to `~/.local/share/makase/makase.gguf` and checks its SHA-256. Press the key, type a request and press Enter. The source, the tests and the training code are at [github.com/itsthecsguy/makase](https://github.com/itsthecsguy/makase).

To use a file you placed by hand, point `MAKASE_MODEL` at it and run `makase doctor`. Makase only loads a file from `~/.local/share/makase` when it matches the checksum of a model it shipped.

## Limits

- English only.
- Trained on the commands of Omarchy 4.5.0 and the settings of Hyprland 0.56.
- Up to three changes per request. Follow-up turns are not supported.
- It needs the `makase` binary and its grammar. On its own it is a small model with a narrow habit.

## License

`makase-135M-Q4_K_M.gguf` is a modified copy of [HuggingFaceTB/SmolLM2-135M](https://huggingface.co/HuggingFaceTB/SmolLM2-135M). I fine-tuned every weight, averaged six runs and quantized the result. The base model is Apache 2.0 and so is this file. The text is in [LICENSE](LICENSE). The two `makase-0.8B` files are Apache 2.0 as well, like their Qwen3.5-0.8B base.

`makase-230M-Q4_K_M.gguf`, the model of Makase 0.3.0, is a modified copy of LiquidAI/LFM2.5-230M-Base and comes under the [LFM Open License v1.0](LICENSE-LFM-1.0). That license lets you use, change and share the model, and it licenses commercial use only to a person or company with less than 10 million US dollars of yearly revenue. No release after 0.3.0 downloads that file.

The Makase code is MIT.
