<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="media/makase-logo-dark.png">
    <img src="media/makase-logo-light.png" alt="Makase" width="380">
  </picture>
</p>

<p align="center">Press a key, type what you want changed on your Omarchy desktop, press Enter.</p>

<p align="center">
  <a href="https://github.com/itsthecsguy/makase/actions/workflows/ci.yml"><img src="https://github.com/itsthecsguy/makase/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/itsthecsguy/makase/releases/latest"><img src="https://img.shields.io/github/v/release/itsthecsguy/makase" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT license"></a>
  <a href="https://huggingface.co/thecsguy/makase-v2-GGUF"><img src="https://img.shields.io/badge/model-64%20MB-orange" alt="Model, 64 MB"></a>
</p>

![Makase on an Omarchy laptop: the bar moves to the bottom, the theme changes to Tokyo Night, and undo puts the theme back](media/makase-demo.gif)

That is a screen recording from an Omarchy 4.5 laptop, with two pauses trimmed. The [49 second launch video](media/makase-launch.mp4) is an animated mock-up with sound.

```
move the bar to the bottom
tokyo night
increase the mouse speed by 50%
change the background to sunset.jpg
move this window to workspace 3
open firefox
pause the music
let ctrl-a go to beginning of line and ctrl-e go to end of line
super shift y opens youtube
remind me in 10 min to call mom
```

Makase reads most everyday requests by itself, from about 38,000 wordings it knows. For the rest a 64 MB model runs on your CPU, inside the `makase` binary. The model can only pick from an allowlist of 62 `omarchy` commands, 214 Omarchy menu entries and 61 settings.

Nothing you type is sent to Makase or anyone else, with three exceptions you ask for yourself. "Search for red shoes" opens that search at Google in your browser, and "search youtube for lofi" does it at YouTube. The plan shows the address first. The second exception is the weather. It comes from wttr.in, through Omarchy's own command, and Makase asks only after you press Enter. If Omarchy's settings have no place, that command first asks geo.omarchy.org where the computer is. The third is the question whether updates are ready. Omarchy then asks its own servers and those of Arch, also only after you press Enter.

"Makase" is Japanese for "leave it to me". Omarchy takes its name from omakase, the same word with an honorific.

## Install

```
omarchy plugin add https://github.com/itsthecsguy/omarchy-makase --enable
```

That is the whole install. You need Omarchy 4.5 or newer on an x86-64 CPU with AVX2, which covers Intel since 2013 and AMD since 2015, or on a 64-bit ARM CPU.

Once enabled, the plugin sets itself up without sudo:

1. **The key.** It binds `SUPER + CTRL + M` to open the box. If that key already does something, Makase leaves it alone and sends a notification that says how to pick another.
2. **The model.** It downloads 64 MB from [Hugging Face](https://huggingface.co/thecsguy/makase-v2-GGUF) to `~/.local/share/makase/makase.gguf` and checks the SHA-256. Open the box while it downloads and you see the progress. A download that was cut off resumes.
3. **The command.** It links `~/.local/bin/makase` to the `makase` command in the plugin folder, so `makase` works in a terminal. A file or a link to another program already at that path is left alone.

[omarchy-makase](https://github.com/itsthecsguy/omarchy-makase) is the plugin folder on its own: three QML files, the strings and the release binary. Each release there names the tag it was built from and the binary's SHA-256.

| Command | What it does |
|---|---|
| `makase setup --key "SUPER + Y"` | Open the box with another key |
| `makase setup --key "SUPER + M" --replace` | Take a key that already does something. `SUPER + M` minimizes a window on a stock Omarchy |
| `makase setup` | Run the setup again, with a progress bar in the terminal |
| `makase doctor` | Check the machine and print one line per finding |
| `makase updates` | Say whether a newer release is out. Makase looks once a day and sends one notification per release. `makase updates off` stops that |
| `omarchy plugin update io.github.itsthecsguy.makase` | Update. A newer model downloads in the background, and the one you have keeps answering until it is there. The running shell picks up the new text box on its own |

## Use

Press `SUPER + CTRL + M` and type a request. Makase shows what it is about to do while you type. Press Enter to do it, or Esc to cancel. Type `undo` to reverse the last change.

How many times you press Enter depends on what is at stake.

- **Once, at any time.** Your words are clear, and undo can reverse the change or nothing is lost by it. You can press Enter before the plan is there. Examples are "mute the sound", "open firefox" and "make this window full screen".
- **Once, after the plan has been there for 0.4 seconds.** Makase is a little less sure, or there is more to read, as with two changes in one request or a screenshot.
- **Twice.** The change cuts a connection, ends something or cannot be taken back, such as turning off Wi-Fi, closing a window or shutting down. A keybinding takes two as well, and so does a plan Makase is not sure of. Holding the key down counts once.

Under the plan are up to three other things you may have meant: something else Makase can do, one of your keys, a menu or a page of the Omarchy manual. Down goes to them and Enter picks one. A click does too. Something that can be undone happens at once then, and anything else shows its plan first. If it is a key or a menu entry of your own, the plan shows the whole command and takes two Enters.

"This window" is the one you were in when you opened the box. The plan shows its title. The box closes by itself before a screenshot, a menu or the lock screen, and after it opened something.

A request that starts with a slash is a command, and needs no model. `/themes`, `/fonts` and `/settings` list what there is to choose from on your machine. `/theme <name>` and `/font <name>` switch to one, with the same plan and the same Enter as any other request. `/undo` reverses the last change, `/misses` is about [the list of failed requests](#the-list-of-failed-requests), and `/help` lists them all.

One request can hold up to eight changes, such as "tokyo night, gaps 12 and bar at the top". If a detail is missing, Makase asks for it. After a change you can go on from it with "a bit more", "no, left" or "turn it off".

You can also ask. "Is Bluetooth on" and "what theme is this" are answered from your desktop as it is now, and "how do I take a screenshot" with the key. Makase also answers questions about the weather, disk space, memory, the processor and how hot it is, the graphics chip, the address, the Wi-Fi network and its password, Bluetooth devices, screens, updates, the time in a city, days until a date, the last notification and sums. It shows the password and the notification only after Enter, and writes them to no file.

A small model writes the nearest thing it knows, also when that is not what you meant. When it is not sure, or when the plan changes something else than you named, the box says so above the plan and takes a second Enter. It also says so when the plan leaves out something from your request, such as another screen or a time. If the request is outside what Makase does, it says so, changes nothing, and lists where to look.

It also works from a terminal.

```
makase ask "make the window borders 4 pixels wide"   # prints a plan with an id
makase apply <id>
makase undo
```

### The list of failed requests

Makase can keep a list of the requests that came to nothing, so that you can read them later or put them in an issue yourself. It is off until you type `/misses on`. Then a request goes in when Makase refused it, when you did not take its plan, or when you undid the change soon after. Reminders, searches, addresses, anything in quotes and anything that looks like a password or another secret are left out. Makase tells those by single words, so look at the list before you show it to anyone.

The list is the file `~/.local/state/makase/misses.jsonl`, which only you can read. It holds at most 200 requests for 30 days, and Makase never sends it anywhere. `/misses` shows it, `/misses off` stops it and keeps what is there, and `/misses clear` deletes it.

## What it can change

- Windows: full screen, floating, on top, bigger, smaller, centered, minimized, see-through, on another workspace or screen, and closed. It works on the window you are in.
- Workspaces and screens: go to one by number, to the next or to an empty one.
- Apps, sites and folders: open them, switch to an app that runs, close it. Search the web or YouTube in your browser.
- Music: play, pause, next, back, skip ahead, and what is playing.
- Themes, fonts, backgrounds, the bar and the dock.
- Gaps, borders, corners, opacity, blur and shadows.
- Pointer speed, scrolling, the touchpad, key repeat, keyboard layouts and Caps Lock.
- Volume, brightness, night light, Bluetooth, Wi-Fi, a VPN that is on, power profiles, and a charge limit where the computer has one.
- The size, refresh rate and rotation of the screen. The change goes back after 15 seconds unless you press Enter to keep it, and Esc takes it back at once. Also the size of the cursor and where the sound comes out.
- Do not disturb for an hour, a shutdown later, a reminder to wake you, airplane mode and emptying the trash. The timers end with a restart or a logout. A shutdown whose time passes while the computer sleeps does not happen.
- Keybindings that open an app, a web app or a menu, press another key, or run a window action. It can also remove one.
- Notifications: clear them all, dismiss the last one or show the last few again, and do not disturb.
- One reminder of several: cancel it, move it, or give it more or less time.
- Apps that start at login, reminders, default apps, screenshots, and lock, restart and shut down.
- Anything in the Omarchy menu, such as installing a listed app or updating the system. Makase opens the entry and Omarchy's own flow takes over.

`makase policy` prints every command and setting the model may pick, and `makase cards` what Makase reads by itself. The keys and menu entries of your own desktop, which you can pick from the rows, are in neither list.

## How it stays safe

- The model never writes a shell command. It decodes under a grammar built from the allowlist, so a reply outside the list cannot be produced.
- The binary checks every reply again before it shows a plan, and runs its commands as argument lists with no shell. The one exception is a key or a menu entry of your own desktop that you pick from a row. Hyprland or Omarchy then runs the command that is in your config, as it does when you press that key.
- Nothing changes until you press Enter. If you press it before the plan is there, it counts for one second and only for a plan that is clear and that undo can reverse or that loses nothing. Any other plan waits until you have seen it.
- A plan takes a second Enter when it touches something you rely on, such as Bluetooth, a default app, an open window or shutting down.
- `undo` reverses the last change, and Makase says so when a change has no automatic undo.
- Your request goes to the binary on standard input. It is stored only if you turn on [the list of failed requests](#the-list-of-failed-requests). The undo history keeps what a change did, such as the text of a reminder. That, the plan waiting for Enter and the list are readable by you alone.
- If the desktop changes between the plan and Enter, such as the key getting bound by something else, Makase shows the plan as it stands now and waits for another Enter.
- The binary has no network code. A web search is opened by your browser, and the weather comes through Omarchy's command. Makase runs `curl` to fetch the model, pinned to one revision and one SHA-256, and loads no file that fails that check. Once a day it runs `git ls-remote` on the plugin's own repository to see whether a newer release is out. That sends nothing about you or your requests, and `makase updates off` stops it.

[docs/design.md](docs/design.md) has the full rules.

## Remove

```
makase setup --remove
omarchy plugin remove io.github.itsthecsguy.makase
```

The first command takes out the key, the model, the `makase` link, the undo history and the list of failed requests. The second removes the plugin folder.

## Build it yourself

```
git clone https://github.com/itsthecsguy/makase
cd makase
cargo test          # no model needed
./install.sh        # builds with the model runtime and installs that build
```

`install.sh` needs `sudo pacman -S --needed rust cmake base-devel git` and takes a few minutes. It fetches llama.cpp at the commit in `llama.commit`, builds a CPU-only binary of about 10 MB, and installs it the same way the plugin does. `./install.sh --uninstall` removes it.

## Status

Version 0.7.0. Early, and tested as far as one person can test it.

- **0.7.0 has not run on a laptop yet**, and no computer with a graphics chip has shown the window that came with 0.6.0. A build of 0.7.0 from before its last fixes ran on Omarchy 4.6.3 and 4.5.0 in virtual machines, where a script opened the box with its key, typed into it, applied changes and undid them. [The design notes](docs/design.md#070-in-virtual-machines) list what it did there.
- Of 600 everyday requests written for 0.7.0, it gets 562 right, and for 1 it shows a wrong plan without a warning. That one does not run on the first Enter. All 600 were looked at while 0.7.0 was made, so expect less for your own words. Before anybody had read the second half, 251 of its 300 were right and 8 were wrong without a warning.
- Install, the model download, plans, apply, undo and remove ran on a laptop with older releases, on Omarchy 4.5.0 and 4.6.1. 0.5.1 has a tag and never went out as an update, so an installed 0.5.0 goes straight to a later release.
- No person has typed into the box of 0.5 or a later release on a computer of their own yet.

0.4.2 adds a first try at [Omarchy A](https://github.com/OrchardLinux/omarchy-a), the port of Omarchy to Apple tablets and phones, written by Tom Ballard. It has run against a stand-in for that port and never on a device. [The design notes](docs/design.md#omarchy-a) say what it needs from the port.

- On 150 requests from Omarchy's public discussions, sealed until the work was done, 0.5.0 showed a wrong plan and no sign of doubt for 12, where 0.4.4 did for 103. Most of them ask for things Makase cannot do.
- Makase gets all 840 requests built on app names the model never saw in training right. Across the five hand-written tests it misses 3 to 5 of 752, depending on the processor. [The model card](https://huggingface.co/thecsguy/makase-v2-GGUF) has every score and the known misses.
- In a virtual machine on an Intel server, the whole box of 0.6.0 was on screen 91 ms after the key and took letters after 56 ms.
- In another on an AMD server, the plan of 0.7.0 for an everyday change was there 10 to 14 ms after the last key. A request that needs the model took about 145 ms at a key every 180 ms, and 180 ms at a key every 80 ms. Enter to done took 134 to 178 ms, before Makase learned to say "done" without waiting for Omarchy's notice. These are medians of 12 requests each. No release since 0.5.1 has been timed on a laptop.
- An empty window stays open so that the box can open fast. It takes about 55 MB of memory on a 1280 by 800 screen. `touch ~/.local/state/makase/no-kept-window` and `omarchy restart shell` turn it off.
- The model's most common miss is binding a key to something it has never heard of. A site it does not know comes back as an app. A program it does not know is taken for a window app unless you say terminal, and Makase reads the program's desktop entry on your machine to settle that. With no entry the guess stands, and the plan shows it before anything changes.

If something fails, run `makase doctor` and open an issue with its output.

## More

- [docs/design.md](docs/design.md) covers how it works, the safety rules, the test scores and how to train your own model.
- [CHANGELOG.md](CHANGELOG.md) lists what changed in each release.
- The model and its card are at [thecsguy/makase-v2-GGUF](https://huggingface.co/thecsguy/makase-v2-GGUF). The models of releases before 0.4 are at [thecsguy/makase-GGUF](https://huggingface.co/thecsguy/makase-GGUF).

MIT for the code and Apache 2.0 for the model weights, like the [SmolLM2-135M](https://huggingface.co/HuggingFaceTB/SmolLM2-135M) base they were trained from. The model of 0.3.0 came under a license with a revenue limit on commercial use, and 0.3.1 replaced it.
