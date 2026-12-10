---
license: apache-2.0
base_model: Qwen/Qwen3.5-0.8B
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

# Makase 0.8B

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

It is Qwen3.5-0.8B with every weight fine-tuned on about 121,000 examples, its vocabulary cut from 248,320 tokens to 32,000, then quantized to Q4_K_M. The file is 343 MB and runs on a CPU.

| File | Size | What it is |
|---|---|---|
| `makase-0.8B-32k-Q4_K_M.gguf` | 343 MB | The current model. `makase setup` downloads this one |
| `makase-0.8B-Q4_K_M.gguf` | 535 MB | The model before the vocabulary cut, kept for comparison |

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

The binary decodes under a grammar built from its allowlist, the installed themes and fonts, and the words of the request. For a keybinding, an autostart entry or a dock pin, the app name must be a word the user typed. A web address typed in the request must come back as typed, and a reminder's message must be a run of the request's words. Every score below was measured with that grammar on. Without it the model can misspell names it has never seen.

## Scores

Five sets of requests written by hand and one stress test, scored through the real binary. A row counts only if the whole reply matches.

| Test | Rows | 343 MB | 535 MB | How clean |
|---|---|---|---|---|
| Fifth | 140 | 98.6% | 99.3% | Never tuned against |
| Fourth | 131 | 98.5% | 97.7% | Its misses shaped one round of training data |
| Third | 114 | 94.7% | 95.6% | Its misses shaped two rounds |
| Second | 176 | 98.3% | 98.3% | Its misses shaped three rounds |
| First | 191 | 97.4% | 97.4% | Its misses shaped four rounds |
| All five | 752 | 734 right | 735 right | |
| Unseen names | 420 | 98.3% | 95.7% | Written to test the vocabulary cut |
| Held-out generated rows | 600 | 99.3% | 99.3% | |

No request from any test is in the training data. For the first four hand tests I read the misses and wrote training rows for the same kinds of request, so those read high. The fifth reads high too, because I wrote it knowing what the training data covers. With 140 rows its 95% interval runs from about 95% to 99.6%.

The two models differ by one row over the 752 hand-written requests, which is less than two training runs on the same data differ by.

The unseen-names test is 420 requests built on Debian package names that no training request contains, such as "pin spamoracle to the dock". It checks that the model can copy a name it has never seen, which is the one thing a smaller vocabulary could hurt. The 535 MB model garbles or drops the name in 6 rows. The 343 MB model does that in none. All 7 of its misses are the choice between a desktop app and a terminal program.

### Where it goes wrong

These are misses of the 343 MB model on the hand tests.

- For a program it has never seen, it guesses between a desktop app and a terminal program. `wezterm`, `newsflash` and `tuba` came back as terminal programs, `zellij` as a desktop app.
- A site it was never shown comes back as an app. "bind super+k to kagi" launches `kagi` instead of opening kagi.com.
- A bare "window transparency" should get a question. The model picks a value.
- "make my mouse a little faster" got the question "Faster or slower?".
- "mute and lock the screen" got the lock and dropped the mute.
- "liberation mono" alone, a font that is not installed, got an installed font instead of the handoff.
- "cat /etc/hosts" was refused, with the wrong reason.
- "switch to the rc channel" opened the color picker entry of the menu.

The binary shows a plan before anything changes, and it checks every reply against its allowlist again, so a wrong reply is a wrong suggestion and not a wrong command run behind your back.

## Speed

On an Intel Core Ultra 5 250K Plus with 6 threads, reading the full prompt takes about 250 ms and writing the reply about 150 ms. A reply is 12 tokens on average. The 535 MB model takes about 265 ms and 220 ms, because every reply token is picked from eight times as many candidates. The binary keeps the evaluated system prompt in a small state file, so a later request only pays for its own tokens.

## Training

The data comes from a larger model working backwards. For each of 3,219 items, the teacher wrote requests a person might type, in 16 styles. An item is a command with its value, a setting, a keybinding, a menu entry, a question topic or a refusal topic. Then the teacher had to pick each request's item back out of a line-up of near misses, and a request it could not place was dropped.

- Teacher: Qwen4-35B-A3B at Q4_K_M, on one RTX 5090.
- 65,130 requests written, 58,644 kept after the line-up.
- About 10,800 requests written by hand or from hand-written patterns. Some are short, such as "quieter" and "too bright", because the teacher writes full sentences and people do not. The patterns cover names and numbers that can be anything: a remap of any key, a background by any name, a gap of any size.
- Keybinding requests copied with the app or site swapped for another name, so the model learns to copy the name in front of it.
- Rows where the theme or font asked for is missing from the lists, answered with a handoff.
- 23,500 rows that join two or three requests into one, answered with one line each, and 2,000 that join four or five, answered with the handoff.
- Every row has its own random theme and font lists.

The result is 116,659 training rows with 41,187 different answers, and 5,324 validation rows. The binary's own checks pass on every answer.

Fine-tuning ran 3 epochs over every weight in float32, with batch size 32, learning rate 3e-5, 5% warmup, and loss on the reply tokens only. It took 67 minutes on the RTX 5090. llama.cpp did the conversion and the Q4_K_M quantization. That is the 535 MB model.

The 343 MB model starts from those weights.

- The kept vocabulary is every token the training prompts use, the 256 byte tokens, the control tokens, and the earliest ASCII merges up to 32,000. A kept token keeps the tokens it is merged from. Every byte is still there, so any text tokenizes, in more pieces when its usual tokens are gone.
- 4,305 rows were added by copying training rows that carry an app or file name and swapping in a Debian package name. Names from the unseen-names test were kept out.
- One more epoch at learning rate 1e-5 ran with text split the way the cut tokenizer splits it. It took 23 minutes.
- The embedding table lost the rows of the dropped tokens, which takes it from 209 MB to 27 MB. The tokenizer lost the merges that lead to them. The transformer blocks are untouched.

Without the extra epoch the cut model gives the same replies as the 535 MB one on all 752 hand-written rows, and garbles 7 more names on the unseen-names test.

## Use

Install the plugin on Omarchy 4.5 or newer:

```
omarchy plugin add https://github.com/itsthecsguy/omarchy-makase --enable
```

It binds `SUPER + CTRL + M`, downloads `makase-0.8B-32k-Q4_K_M.gguf` to `~/.local/share/makase/makase.gguf` and checks its SHA-256. Press the key, type a request and press Enter. The source, the tests and the training code are at [github.com/itsthecsguy/makase](https://github.com/itsthecsguy/makase).

To place the file by hand, put it at `~/.local/share/makase/makase.gguf`, or point `MAKASE_MODEL` at it, then run `makase doctor`.

## Limits

- English only.
- Trained on the commands of Omarchy 4.5.0 and the settings of Hyprland 0.56.
- Up to three changes per request. Follow-up turns are not supported.
- A word outside the 32,000 kept tokens, such as non-English text, is read byte by byte.
- It needs the `makase` binary and its grammar. On its own it is a small model with a narrow habit.

## License

Apache 2.0, the same as the Qwen3.5-0.8B base.
