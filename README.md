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
do not disturb for an hour
what's the wifi password
super shift y opens youtube
remind me in 10 min to call mom
```

[What you can ask](#what-you-can-ask) has the whole list, and [what it does not do](#what-it-does-not-do) the rest.

Makase reads most everyday requests by itself, from about 51,000 wordings it knows. For the rest a 64 MB model runs on your CPU, inside the `makase` binary. The model can only pick from an allowlist of 62 `omarchy` commands, 214 Omarchy menu entries and 61 settings.

Nothing you type is sent to Makase. Three kinds of request go out to somebody else, and all of them wait for your Enter.

- "Search for red shoes" opens that search at Google in your browser, and "search youtube for lofi" or "search amazon for a desk lamp" does it at the site you name. The plan shows the address first.
- "What's the weather" asks wttr.in, through Omarchy's own command. That sends the place in Omarchy's settings and not your words. Without a place there, the command first asks geo.omarchy.org where the computer is.
- "Are there any updates" asks the servers of Arch and Omarchy, through Omarchy's own command.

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
- **Twice.** The change cuts a connection, ends something or cannot be taken back, such as turning off Wi-Fi, closing a window, emptying the trash or shutting down. So does a change of the screen's size, rate or rotation. A keybinding takes two as well, and so does a plan Makase is not sure of. Holding the key down counts once.

Under the plan are up to three other things you may have meant: something else Makase can do, one of your keys, a menu or a page of the Omarchy manual. Down goes to them and Enter picks one. A click does too. Something that can be undone happens at once then, and anything else shows its plan first. If it is a key or a menu entry of your own, the plan shows the whole command and takes two Enters.

"This window" is the one you were in when you opened the box. The plan shows its title. The box closes by itself before a screenshot, a menu or the lock screen, and after it opened something.

A request that starts with a slash is a command, and needs no model. `/themes`, `/fonts` and `/settings` list what there is to choose from on your machine. `/theme <name>` and `/font <name>` switch to one, with the same plan and the same Enter as any other request. `/undo` reverses the last change, `/misses` is about [the list of failed requests](#the-list-of-failed-requests), and `/help` lists them all.

One request can hold up to eight changes, such as "tokyo night, gaps 12 and bar at the top". After a change you can go on from it with "a bit more", "no, left" or "turn it off".

If a detail is missing, Makase asks for it. "Rotate the screen" gets "Which way?", and then "left" is enough. Your old words are selected, so just type over them. The answer has to come next, within a minute.

A small model writes the nearest thing it knows, also when that is not what you meant. When it is not sure, or when the plan changes something else than you named, the box says so above the plan and takes a second Enter. It also says so when the plan leaves out something from your request, such as another screen or a time. If the request is outside what Makase does, it says so and changes nothing. Often it also lists where to look.

It also works from a terminal.

```
makase ask "make the window borders 4 pixels wide"   # prints a plan with an id
makase apply <id>
makase undo
```

A new size, rate or rotation of the screen goes back after 15 seconds there too. `makase keep <id>` keeps it.

### The list of failed requests

Makase can keep a list of the requests that came to nothing, so that you can read them later or put them in an issue yourself. It is off until you type `/misses on`. Then a request goes in when Makase refused it, when you did not take its plan, or when you undid the change soon after. Reminders, searches, addresses, anything in quotes and anything that looks like a password or another secret are left out. Makase tells those by single words, so look at the list before you show it to anyone.

The list is the file `~/.local/state/makase/misses.jsonl`, which only you can read. It holds at most 200 requests for 30 days, and Makase never sends it anywhere. `/misses` shows it, `/misses off` stops it and keeps what is there, and `/misses clear` deletes it.

## What you can ask

Use your own words. "Help" in the box gives you a few to start with. These are examples, and every one of them works as it stands if your computer has the app or the part it names.

| About | For example |
|---|---|
| The window you are in | "full screen", "keep this window on top", "let this window float", "center this window", "make this window bigger", "make this window see-through", "minimize this window", "move this window to the other screen", "close this window" |
| Other windows | "put these side by side", "swap the two windows", "minimize spotify", "move firefox to workspace 2", "bring back the minimized window" |
| Workspaces and screens | "go to workspace 3", "next workspace", "go to an empty workspace", "go to the other screen" |
| Apps, sites and folders | "open firefox and spotify", "go to slack", "close spotify", "open github.com", "open my downloads", "open the last screenshot", "open a private window" |
| The web | "search for red shoes", "search youtube for lofi", "search amazon for a desk lamp", and about 40 more sites |
| Music | "pause the music", "next song", "skip ahead 30 seconds", "what song is this" |
| Sound | "volume 40", "turn it up by 10", "mute the sound", "mute the microphone", "mic to 80", "play music on the tv", "switch to my headphones", "use the usb mic" |
| Looks | "tokyo night", "a green theme", "use a light theme", "next background", "set the font to hack nerd font", "make the text bigger", "round corners", "no gaps", "turn off animations" |
| The bar and the dock | "move the bar to the left", "hide the bar", "make the bar transparent", "move the dock to the left", "hide the dock", "pin firefox to the dock" |
| The screen | "set the resolution to 1080p", "1080p at 60 hz", "rotate the screen to the left", "make everything bigger", "brightness 50", "night light on", "turn the screen off", "turn off the laptop screen", "mirror my screen", "keep the screen awake" |
| Mouse, touchpad and keyboard | "make the mouse faster", "make the cursor bigger", "reverse the scrolling", "turn off the touchpad", "turn caps lock into escape", "make the keys repeat faster", "add a german keyboard layout" |
| Keys | "super shift y opens youtube", "super t opens the terminal", "let ctrl-a go to beginning of line and ctrl-e go to end of line", "remove the key super shift y" |
| Connections | "turn off wifi", "turn bluetooth on", "disconnect the vpn", "airplane mode", "airplane mode off" |
| Notifications | "do not disturb", "do not disturb for an hour", "do not disturb until 5pm", "clear the notifications" |
| Reminders and waking up | "remind me in 10 minutes to call mom", "remind me at 5pm to stretch", "remind me friday at 2pm to call the bank", "set a timer for 10 minutes", "show my reminders", "add 5 minutes to the timer", "clear the reminders", "wake me at 7" |
| Power | "lock the screen", "sleep", "log out", "restart the computer", "shut down", "shut down in 20 minutes", "don't shut down", "save power", "stop charging at 80%" |
| Pictures and text from the screen | "take a screenshot", "record the screen", "stop recording", "copy the text from the screen", "pick a color", "open the clipboard history", "open the emoji picker" |
| The system | "update my computer", "install steam", "uninstall steam", "start spotify at login", "make firefox the default browser", "change the time zone", "share a file", "empty the trash", "start dictation" |

You can ask questions too. Makase reads the answer from your computer at that moment and changes nothing.

| About | For example |
|---|---|
| How something is set | "is bluetooth on", "what theme is this", "is my mic muted", "how full is the battery", "which version of omarchy is this" |
| How to do something | "how do I take a screenshot", "what does super w do" |
| What is going on | "what's open", "which workspace am I on", "how many screens are there", "am I recording" |
| The computer | "how much disk space is left", "how much memory is free", "which graphics card do I have", "what's my ip address" |
| The network | "which wifi am I on", "what's the wifi password" |
| The last notification | "what did the last notification say" |
| The weather and the time | "what's the weather", "what time is it", "what time is it in tokyo" |
| Sums | "what is 15% of 80", "(3 + 4) * 2" |

Good to know:

- A new size, refresh rate or rotation of the screen goes back after 15 seconds unless you press Enter to keep it. Esc takes it back at once. It has to be a request of its own.
- The Wi-Fi password and the notification show only after Enter and go with your next key. Makase writes them to no file.
- The timers for do not disturb and for a shutdown end with a restart or a logout. If the computer sleeps when it should shut down, it does not shut down.
- "Wake me at 7" is a reminder on the screen. The computer has to be on and awake, and the screensaver covers it.
- Turning airplane mode off turns on only what was on before. That works if Makase turned it on.
- Makase cannot search your files. "Find my tax letter" offers the file manager.
- For anything in the Omarchy menu, such as installing an app or an update, Makase opens the entry and Omarchy's own flow takes over.
- "That's not what I wanted" tells you what the last change was. "My computer is slow" and "there is no sound" show where to look.

`makase policy` prints every command and setting the model may pick, and `makase cards` what Makase reads by itself. The keys and menu entries of your own desktop, which you can pick from the rows, are in neither list.

## What it does not do

Makase says no to these, or does a part and warns you.

- **Later, again or when something happens.** Only do not disturb, a shutdown and a reminder take a time. "Restart in 10 minutes", "night light at sunset" and "remind me every day at 9 to stretch" do not work. "Mute the sound for ten minutes" mutes it, and the box says that it stays muted.
- **Inside an app.** It does not click, type, read your mail or calendar, fill in a page or pick a song.
- **Programs at login.** It adds one and cannot take one out. It tells you which file has the line.
- **Files.** It opens a folder by its name. It does not find, rename, move, print or delete files, apart from emptying the trash.
- **One app or one screen alone.** Volume, notifications, themes and brightness are for the whole desktop.
- **Connecting.** It turns Wi-Fi and Bluetooth on and opens their panels. You pick the network or the headphones there. It can disconnect a VPN and not connect one.
- **General questions.** It is no chatbot and looks nothing up. The weather is the one now and for your own place, so there is no forecast and no other city. Sums have no units or currencies.
- **Commands.** It runs no shell command you type, and it cannot put one on a key.

## How it stays safe

- The model never writes a shell command. It decodes under a grammar built from the allowlist, so a reply outside the list cannot be produced.
- The binary checks every reply again before it shows a plan, and runs its commands as argument lists with no shell. The one exception is a key or a menu entry of your own desktop that you pick from a row. Hyprland or Omarchy then runs the command that is in your config, as it does when you press that key.
- Nothing changes until you press Enter. If you press it before the plan is there, it counts for one second and only for a plan that is clear and that undo can reverse or that loses nothing. Any other plan waits until you have seen it.
- A plan takes a second Enter when it touches something you rely on, such as Bluetooth, a default app, an open window, the trash or shutting down.
- `undo` reverses the last change, and Makase says so when a change has no automatic undo.
- Your request goes to the binary on standard input. It is stored only if you turn on [the list of failed requests](#the-list-of-failed-requests). The undo history keeps what a change did, such as the text of a reminder. That, the plan waiting for Enter and the list are readable by you alone.
- If the desktop changes between the plan and Enter, such as the key getting bound by something else, Makase shows the plan as it stands now and waits for another Enter.
- The binary has no network code. Your browser opens a web search, and the weather comes through Omarchy's command. Makase runs `curl` to fetch the model, pinned to one revision and one SHA-256, and loads no file that fails that check. Once a day it runs `git ls-remote` on the plugin's own repository to see whether a newer release is out. That sends nothing about you or your requests, and `makase updates off` stops it.

[docs/design.md](docs/design.md) has the full rules.

## Remove

```
makase setup --remove
omarchy plugin remove io.github.itsthecsguy.makase
```

The first command takes out the key, the model, the `makase` link, the undo history and the list of failed requests. It also calls off a shutdown that Makase has set, and ends a do not disturb that has a timer. The second removes the plugin folder.

## Build it yourself

```
git clone https://github.com/itsthecsguy/makase
cd makase
cargo test          # no model needed
./install.sh        # builds with the model runtime and installs that build
```

`install.sh` needs `sudo pacman -S --needed rust cmake base-devel git` and takes a few minutes. It fetches llama.cpp at the commit in `llama.commit`, builds a CPU-only binary of about 10 MB, and installs it the same way the plugin does. `./install.sh --uninstall` removes it.

## Status

Version 0.8.0. Early, and tested as far as one person can test it.

<!-- NUMBERS-0.8.0: count again on the released commit, and say on which Omarchy releases that build ran. -->

- Of 600 everyday requests in the tests, it gets 579 right, 14 of them with a warning. 2 get a wrong plan with a warning, 1 gets a wrong plan without one, and 18 get no plan. None of the wrong ones runs on the first Enter. All 600 were looked at while 0.7.0 was made, so expect less for your own words.
- **0.8.0 has not run on a laptop.** The screen, the timers and the questions each ran on Omarchy 4.6.3 in a virtual machine, on a build of their own before they were put together. Three builds with everything in them ran there too, the last one on 4.5.0 as well, where a script typed a few hundred requests into the box. [The design notes](docs/design.md#080-in-virtual-machines) list what they did. The size, rate and rotation of a real screen, Bluetooth and a real battery are not tested there, because such a machine has none of them.
- No computer with a graphics chip has shown the window that came with 0.6.0.
- Install, the model download, plans, apply, undo and remove ran on a laptop with older releases, on Omarchy 4.5.0 and 4.6.1. 0.5.1 has a tag and never went out as an update, so an installed 0.5.0 goes straight to a later release.
- No person has typed into the box of 0.5 or a later release on a computer of their own yet.

0.4.2 adds a first try at [Omarchy A](https://github.com/OrchardLinux/omarchy-a), the port of Omarchy to Apple tablets and phones, written by Tom Ballard. It has run against a stand-in for that port and never on a device. [The design notes](docs/design.md#omarchy-a) say what it needs from the port.

- On 150 requests from Omarchy's public discussions, sealed until the work was done, 0.5.0 showed a wrong plan and no sign of doubt for 12, where 0.4.4 did for 103. Most of them ask for things Makase cannot do.
- Makase gets all 840 requests built on app names the model never saw in training right. Across the five hand-written tests it misses 3 to 5 of 752, depending on the processor. [The model card](https://huggingface.co/thecsguy/makase-v2-GGUF) has every score and the known misses.
- In a virtual machine on an Intel server, the whole box of 0.6.0 was on screen 91 ms after the key and took letters after 56 ms.
- In others, the plan of a 0.7.0 build for an everyday change was there 10 ms after the last key. A request that needs the model took 92 ms at a key every 180 ms, and 158 ms at a key every 80 ms. Enter to done took 51 to 62 ms. These are medians of 36 requests each, from a build before the last fixes. No release since 0.5.1 has been timed on a laptop.
- An empty window stays open so that the box can open fast. It takes about 55 MB of memory on a 1280 by 800 screen. `touch ~/.local/state/makase/no-kept-window` and `omarchy restart shell` turn it off.
- The model's most common miss is binding a key to something it has never heard of. A site it does not know comes back as an app. A program it does not know is taken for a window app unless you say terminal, and Makase reads the program's desktop entry on your machine to settle that. With no entry the guess stands, and the plan shows it before anything changes.

If something fails, run `makase doctor` and open an issue with its output.

## More

- [docs/design.md](docs/design.md) covers how it works, the safety rules, the test scores and how to train your own model.
- [CHANGELOG.md](CHANGELOG.md) lists what changed in each release.
- The model and its card are at [thecsguy/makase-v2-GGUF](https://huggingface.co/thecsguy/makase-v2-GGUF). The models of releases before 0.4 are at [thecsguy/makase-GGUF](https://huggingface.co/thecsguy/makase-GGUF).

MIT for the code and Apache 2.0 for the model weights, like the [SmolLM2-135M](https://huggingface.co/HuggingFaceTB/SmolLM2-135M) base they were trained from. The model of 0.3.0 came under a license with a revenue limit on commercial use, and 0.3.1 replaced it.
