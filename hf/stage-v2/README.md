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

# Makase 135M v2

The model inside [Makase](https://github.com/itsthecsguy/makase) 0.4 and later, a text box for the Omarchy desktop. You type what you want changed, and the model turns it into one to three actions from a fixed list.

```
omarchy plugin add https://github.com/itsthecsguy/omarchy-makase --enable
```

That one command installs Makase and downloads this model. You do not need to fetch the file yourself.

```
move the bar to the bottom           ->  C bar position bottom
tokyo night                          ->  C theme set Tokyo Night
remind me in 10 min to call mom      ->  C reminder 10 call mom
super shift y opens youtube          ->  Bw SUPER+SHIFT+Y|youtube
increase the mouse speed by 50%      ->  S input.sensitivity up 50%
change the background to sunset.jpg  ->  C theme bg set sunset.jpg
let ctrl-a go to beginning of line   ->  Bk CTRL+A|HOME
```

It is [SmolLM2-135M](https://huggingface.co/HuggingFaceTB/SmolLM2-135M) with its vocabulary cut from 49,152 tokens to 6,144 and every weight fine-tuned on about 496,000 examples. Five such runs were averaged into one set of weights and quantized to Q4_0. The file is 64 MB, runs on a CPU and is Apache 2.0.

| File | Size | License | What it is |
|---|---|---|---|
| `makase-135M-v2-Q4_0.gguf` | 64 MB | Apache 2.0 | The model of Makase 0.4. `makase setup` downloads this one |

The models of Makase 0.1 to 0.3.2 are at [thecsguy/makase-GGUF](https://huggingface.co/thecsguy/makase-GGUF). They write JSON. This one writes a shorter form that a Makase binary before 0.4 cannot read, which is why it has a repository of its own.

This is not a chat model. It answers any input with one to three short lines, and it was only ever trained to do that.

## What it says

One action per line, in one of these forms.

```
C bar position bottom
M install.editor.zed
Bw SUPER+SHIFT+E|https://app.hey.com|Email
Bl SUPER+G|gimp
Bt SUPER+B|btop
Bk CTRL+A|HOME
Bd SUPER+Q|close-window
Br SUPER+N|C toggle nightlight
U SUPER+F
S input.sensitivity up 50%
A slack
Q1
H4
```

`C` is the words of an `omarchy` command and `M` opens an entry of the Omarchy menu. `B` is a keybinding, and its second letter says what the key does: `w` opens a web app, `l` a program, `t` a terminal program, `o` an Omarchy launcher, `m` a menu, `p` a panel, `k` presses another key, `d` is one of 58 window actions and `r` runs an allowlisted command. `U` removes a binding. `S` changes one of 61 settings to an exact value, a relative change or its default. `A` starts a program at login. `Q` with a number is one of 27 fixed questions, for a request that left out a detail. `H` with a number is one of 8 fixed reasons, for a request that is real but outside what Makase does.

The model of 0.3.2 wrote the same things as JSON, such as `{"bind":"CTRL + A","key":"HOME"}`. A reply was 13.0 tokens long on average then and is 6.7 now. Each token is one pass through the model, so the reply takes about a third of the time.

A request can hold up to three changes, and the reply then has one line per change. A question or a handoff is always the whole reply. Four or more changes get the handoff "Makase makes up to three changes at a time."

The model covers 62 `omarchy` command rules, 214 entries of the Omarchy menu and 61 Hyprland and desktop settings. That is themes, fonts, backgrounds, bar and dock, gaps, borders, corners, opacity, pointer and touchpad behavior, key repeat, keyboard layouts, Caps Lock swaps, idle times, the clock format, volume, brightness, night light, Bluetooth, power profiles, reminders, default apps, screenshots, installing or removing a listed app, and lock, log out, restart and shut down.

## Prompt

The `makase` binary builds this exact text. The theme and font lists come from the machine, so the model picks from what is installed.

```
<|im_start|>system
Makase.
Themes: Catppuccin, Gruvbox, Nord, Tokyo Night
Fonts: Adwaita Mono, JetBrainsMono Nerd Font<|im_end|>
<|im_start|>user
move the bar to the bottom<|im_end|>
<|im_start|>assistant
```

The reply ends with `<|im_end|>`. The file's metadata holds `makase.wire_version = 2` and `makase.prompt_version = 2`, and the binary reads them to pick this prompt, the grammar and the reply parser. A file without them is read as version 1, the JSON form.

The binary decodes under a grammar built from its allowlist, the installed themes and fonts, and the words of the request. For a keybinding, an autostart entry or a dock pin, the app name must be a word the user typed. A web address typed in the request must come back as typed, and a reminder's message must be a run of the request's words. Every score below was measured with that grammar on. Without it the model can misspell names it has never seen.

## Scores

Scored through the Makase 0.4 binary. A row counts only if the whole reply matches. The last column is the 105 MB model of Makase 0.3.2, through the 0.3.2 binary.

| Test | Rows | 64 MB | 105 MB |
|---|---|---|---|
| Fifth hand-written set | 140 | 139 | 140 |
| Fourth | 131 | 129 | 128 |
| Third | 114 | 111 | 111 |
| Second | 176 | 175 | 174 |
| First | 191 | 190 | 186 |
| All five | 752 | 744 | 739 |
| Unseen names | 420 | 420 | 420 |
| Held-out generated rows | 600 | 599 | 597 |
| Unseen names, second set | 420 | 420 | 420 |
| Reminders with unseen tasks | 120 | 120 | 120 |
| Held-out generated rows, second set | 1,200 | 1,191 | 1,190 |

Read these with four things in mind.

- The 64 MB column is the binary and the model together. The 0.4 binary has three rules that change a reply after the model wrote it, or answer in its place. A key bound to a known website as if it were a program becomes the web app. A program is a terminal program only when the request says so or the program is one of 128 known ones. A request that is only the name of an installed theme or font never reaches the model. Before those rules, this file missed 14 or 15 of the hand-written requests and 2 of the 840 names.
- No test is clean for this model. I trained nine runs and picked this average of five from six candidates after scoring each on every row of the table. I wrote the three rules after reading its misses.
- No request from any test is in the training data. The training rows are the ones the 105 MB model was trained on.
- The hand-written sets shaped the training data over several rounds, back when the first Makase model was built. Every model since inherits that, so those rows read high.

The unseen-names tests are requests built on Debian package names that no training request contains, such as "pin spamoracle to the dock". They check that the model can copy a name it has never seen.

### Where it goes wrong

These are the 8 misses on the hand-written sets.

- "bind super+shift+d to newsflash" bound the key to the Notion web app. The model has never seen Newsflash and answered with a site it knows.
- "bind super + z to zellij" is planned as a desktop app. An unknown program is a desktop app unless the request says terminal, and `zellij` is not among the 128 terminal programs the binary knows.
- "bind super e to eyedropper" bound the key to the color picker entry of the menu.
- "bind super+k to run ~/scripts/sync.sh" should be refused. The model bound the key to `code`.
- "mute, lock, hide the bar and turn on the night light" and "louder, dimmer, lock, and hide the bar" are four changes each and should get the handoff. The model started on them.
- "reboot this thing" got the question "Restart what: Wi-Fi, Bluetooth, audio, the shell or the computer?".
- "window transparency" should get a question. The model turned transparency on.

The aarch64 build misses two more on GitHub's ARM runner. "switch themes" opened the menu entry that updates themes, and "install node" opened the entry that installs a package by name. The model file is the same, so the likely cause is arithmetic that rounds differently on the two processor types.

The binary shows a plan before anything changes, and it checks every reply against its allowlist again, so a wrong reply is a wrong suggestion and not a wrong command run behind your back.

## Speed

On an Intel Core Ultra 5 250K Plus with 6 threads, a whole request takes about 48 ms from starting the binary to the plan, where Makase 0.3.2 and its model took about 135 ms. The text box of 0.4 keeps one process open while it is on screen, and a request in it takes about 25 ms. The process peaks at 88 MB of memory, against 228 MB.

On a 2021 laptop with an i7-1185G7, a request as a process of its own takes about 76 ms, where 0.3.2 took about 164 ms.

## Training

The data is the set the 105 MB model was trained on: 496,240 training rows and 5,324 validation rows. [Its model card](https://huggingface.co/thecsguy/makase-GGUF) says how the rows were made. The answers were rewritten from JSON to the compact form, which changes no request and no meaning.

Three things are new.

- The vocabulary. The policy and the training rows use a small part of SmolLM2's 49,152 tokens. The 6,144 kept are the control tokens, every token of one character, every token a string of the allowlist is made of, and then the tokens the rows use most. They cover 99.90% of the tokens in the rows. A rare word made of dropped tokens is spelled in smaller pieces and decodes to the same text. With the same seed, a model with the full vocabulary got 98.76% of the validation rows right and one with the cut vocabulary 98.74%.
- The reply form. With the same seed and learning rate, one run that writes JSON missed 18 hand-written requests and one that writes the compact form missed 17 to 19. A shorter form that numbers the settings, menu entries and window actions missed 22, so this model writes their names.
- The quantization. Q4_K_M keeps some weights at 5, 6 and 8 bits and made a 78 MB file. Q4_0 made this 64 MB one, and the two missed the same requests in every test.

Fine-tuning ran 1 epoch over every weight in float32, with batch size 32, 5% warmup, and loss on the reply tokens only. Nine runs were trained on one RTX 5090: seeds 7, 1, 2, 3 and 4 at learning rate 1e-4, and seeds 7, 1, 2 and 3 at 2e-4. On the validation rows they get 98.70% to 98.95% of replies exactly right. The runs were then tried best first, and one was kept only if the average with it got at least as many validation replies right as the average without it. That kept five: seeds 7 and 2 at 2e-4 and seeds 4, 3 and 7 at 1e-4. Their average gets 99.1%. llama.cpp did the conversion and the Q4_0 quantization.

I also tried a model of 18.8M weights, cut out of this one and trained on its odds. It answers in 5 ms and is not good enough: it missed 23 of the 752 hand-written requests and 42 of the 120 reminders, where it cut the task short after its first word.

The scripts are in [`train/`](https://github.com/itsthecsguy/makase/tree/main/train) of the source repository.

## Use

Install the plugin on Omarchy 4.5 or newer:

```
omarchy plugin add https://github.com/itsthecsguy/omarchy-makase --enable
```

It binds `SUPER + CTRL + M`, downloads `makase-135M-v2-Q4_0.gguf` to `~/.local/share/makase/makase.gguf` and checks its SHA-256. Press the key, type a request and press Enter. The source, the tests and the training code are at [github.com/itsthecsguy/makase](https://github.com/itsthecsguy/makase).

To use a file you placed by hand, point `MAKASE_MODEL` at it and run `makase doctor`. Makase only loads a file from `~/.local/share/makase` when it matches the checksum of a model it shipped.

## Limits

- English only.
- Trained on the commands of Omarchy 4.5.0 and the settings of Hyprland 0.56.
- Up to three changes per request. Follow-up turns are not supported.
- It needs the `makase` binary, version 0.4 or newer, and its grammar. On its own it is a small model with a narrow habit, and its vocabulary holds little beyond the words of a desktop.

## License

`makase-135M-v2-Q4_0.gguf` is a modified copy of [HuggingFaceTB/SmolLM2-135M](https://huggingface.co/HuggingFaceTB/SmolLM2-135M). I cut its vocabulary, fine-tuned every weight, averaged five runs and quantized the result. The base model is Apache 2.0 and so is this file. The text is in [LICENSE](LICENSE).

The Makase code is MIT.
