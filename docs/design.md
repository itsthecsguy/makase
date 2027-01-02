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

Makase reads most everyday requests with [cards](#cards), which are lists of phrases. A small model reads the rest. It runs on your CPU, inside the `makase` binary. Nothing the user types is sent anywhere, except for a web search they ask for, which goes to their browser. A question about the weather goes to wttr.in through Omarchy's own command, without the words of the request.

Nothing of Makase stays running between uses. Setup runs when the plugin loads. It binds the key, fetches the model, reads the theme and font names into the model, looks once a day for a newer release and exits. After a change that opens or moves something, [a small helper](#who-gets-the-keyboard) can go on for up to 10 seconds. [An empty window](#the-window-it-opens-in) stays open for the box, in Omarchy's own shell. While a [timer](#timers) is set, systemd has it and no process of Makase waits.

## Status

Early. The binary, the model and the training pipeline work and are tested. Version 0.2 ran end to end on one real Omarchy 4.5.0 laptop: install, download, plan, apply, undo and remove. The updates to 0.3.0, 0.3.1 and 0.3.2 ran on the same laptop. The aarch64 build runs on ARM Linux in CI and has not run on an ARM Omarchy desktop.

0.4.0 to 0.4.3 went out without an update on that laptop, which was offline on the day of all four releases. A build of 0.4.0 ran there earlier from a folder beside the installed release. It came back on the evening of the 0.4.3 release, by then on Omarchy 4.6.1, and went from 0.3.2 to 0.4.3 with `omarchy plugin update`. Setup downloaded the 0.4 model, `makase doctor` passed, and 13 test requests got the right plan or the right refusal. Nobody has typed into the 0.4 text box on a real desktop yet.

0.5.0 ran on Omarchy 4.6.2 in a virtual machine, where it was typed into with real key presses. See [what it did there](#typed-into-on-omarchy-462-in-a-virtual-machine).

A test build of 0.5.1 ran on the Omarchy 4.6.1 laptop, where a script typed into the box. See [what ran there](#a-test-build-of-051-on-the-same-laptop).

0.5.1 has a tag and never went out to installed copies. So the update to 0.6.0 comes over 0.5.0 or an older release.

0.6.0 ran on Omarchy 4.6.3 in a virtual machine, where a script typed into the box. No laptop and no computer with a graphics chip has run it. See [what it did there](#060-on-omarchy-463-in-a-virtual-machine).

0.6.1 adds the notification requests and a check on what a plan is about. A script typed them into the box in the same kind of virtual machine. See [what ran there](#061-in-the-same-machine).

0.7.0 adds the cards, the rows while typing and one Enter for a clear request. It ran on Omarchy 4.6.3 in a virtual machine, and a build from before the last fixes on 4.5.0. No laptop has run it. See [what ran there](#070-in-virtual-machines).

0.8.0 is not released. Its cards for the screen, the timers and the questions ran on Omarchy 4.6.3 in virtual machines, each part on a build of its own, and those for the screen on 4.5.0 too. Three merged builds ran on 4.6.3 after that, the last one on 4.5.0 too. See [what ran there](#080-in-virtual-machines).

0.4.4 ran on that laptop before its release, from a folder beside the installed 0.4.3. See [what ran on 4.6.1](#checked-on-a-real-omarchy-461-laptop). The update to it ran there right after the release.

0.4.2 is a first try at Omarchy A, the port to Apple tablets and phones. It has run against a stand-in for the port and on no device. See [Omarchy A](#omarchy-a).

| Part | State |
|---|---|
| Cards | Done. 339 of them. 236 were in the first builds of 0.7.0, and 235 of those were each asked for at least once on Omarchy 4.6.3 in a virtual machine, with undo where they have one. The one left is staying awake for a request with a time, because the screen of that machine stays awake already. 11 more came with the later repairs of 0.7.0. Each of them ran [on 4.6.3 and 4.5.0](#undo-and-the-last-cards-of-070). Of the 88 of 0.8.0, 28 ran there before their part was merged, and [the merged builds](#080-in-virtual-machines) tried more of them. "Take a screenshot" got no further than waiting for somebody to pick a part of the screen. Brightness, the keyboard light, full power, the charge limit and dictation could not show an effect there, because the machine lacks the parts |
| Allowlist, argument checks, risk tiers | Done. 62 command rules the model knows, four it does not, 214 menu entries and 61 settings. The first 38 rules are checked against the command list a real Omarchy 4.5.0 laptop printed |
| Settings, key remaps, autostart | Written from Hyprland 0.56 and Omarchy 4.5 sources, unit tested against a fake `hyprctl`. The window gaps, the border width and the corner radius were applied and undone on a real laptop, and those and the volume on Omarchy 4.6.3 in a virtual machine. The rest were not |
| Keybinding writer with conflict check and rollback | Done, unit tested against a fake `hyprctl` |
| Undo journal | Done, unit tested |
| Model inside the binary | Done. llama.cpp linked statically, CPU only, built for x86-64 with AVX2 and for aarch64. [Our own code](#the-sums) does most of the work with what the processor has beyond that |
| Fine-tuned model | Trained and published on Hugging Face. See [the model](#the-model) |
| Text box plugin | Done. Ran on a real Omarchy 4.5.0 laptop, typed by a person and driven by a script. The boxes of 0.5, 0.6 and 0.7 were typed into by a script, in virtual machines with Omarchy 4.6.2 and 4.6.3 |
| `omarchy plugin add` install | Done. Ran on the same laptop: key bound, model downloaded and checked, command linked |
| `install.sh` | Ran in a throwaway home on a Linux box with stand-in `omarchy` and `hyprctl`. Not run on a real desktop |

## How it works

The text box in `plugin/ui/Makase.qml` runs `bin/makase` in the plugin folder and reads one JSON event per line. `bin/makase` is an sh script. It reads the processor type from `/proc/sys/kernel/arch` and replaces itself with `bin/x86_64/makase` or `bin/aarch64/makase`, so one plugin folder serves both.

```
makase ask "move the bar to the bottom"
{"event":"proposal","id":"18a3f0c2","tier":"apply","summary":"Move the bar to the bottom","detail":"omarchy bar position bottom","replaces":null,"changed":false,"hides":false,"once":true,"leaves":"stays","card":"bar.place"}

makase apply 18a3f0c2
{"event":"applied","summary":"Move the bar to the bottom","undoable":true,"note":null}

makase undo
{"event":"undone","summary":"Move the bar to the bottom"}
```

While it is open, the text box keeps one `makase session` process and writes each request to its standard input. A command line is in the process list for every user of the machine to read, and standard input is not. `makase ask` answers one request and leaves. It reads the request from standard input too, and a terminal can still pass it as words. The box falls back to `ask` when a session cannot start. [The session](#the-session) has the details.

Either way the first of these that has an answer gives it.

1. The undo words, such as "undo that".
2. [A way to go on from the last change](#going-on-from-the-last-change), such as "a bit more".
3. [Slash commands](#slash-commands), [requests about notifications](#notifications) and [the name of a theme or font](#requests-that-need-no-model).
4. [The cards](#cards).
5. [Questions about the desktop](#questions).
6. The model.

The rows come beside all that and decide nothing. See [rows while typing](#rows-while-typing).

The first five need no model. They work while it is still being downloaded.

The model's part has five steps.

1. Reads the machine's own lists: what `omarchy commands --all --json`, `omarchy theme list` and `omarchy font list` print. They come from a kept copy while nothing on disk has changed. See the next section.
2. Builds a grammar from the allowlist, those lists and the request. A theme that is not installed is not in the grammar. A command this Omarchy lacks is, and the planner refuses it by name. Through 0.4.2 it was left out, and "turn off the touchpad" on an Omarchy without that command became the nearest one that was there.
3. Runs the model under that grammar. The reply is one to three short lines, one action each.
4. Parses each line into an action and checks it against the allowlist again.
5. Prints a plan. Nothing changes until `makase apply`.

A question takes another way. See [questions](#questions). A plan the model was not sure of carries a mark that says so. See [when it is not sure](#when-it-is-not-sure).

### Cards

A card is one thing Makase can do. `src/cards/` has 339 of them in seven tables: what Omarchy's commands did before 0.7.0, things outside of Omarchy such as the music player, windows and workspaces, opening things, and since 0.8.0 values of the screen and the sound, timers, and questions. A card has a title, the sentence for when it is done, how it is done, what it costs if it was not meant, and what the box does around it. `makase cards` prints them.

A card is done in one of two ways. Most run an `omarchy` command that is in the allowlist anyway. The others are a deed, which one of `src/window.rs`, `src/apps.rs`, `src/media.rs`, `src/outside.rs`, `src/screen.rs`, `src/timers.rs` and `src/facts.rs` carries out. The model cannot write a card, because its grammar has no word for one.

The phrases that lead to a card are in `src/data/phrases/`. A line has the card, `say`, `may` or `ask`, and the phrase, such as

```
window.float	say	[make|let|have] <it> float
```

`[a|b]` is one of these, `(a|b)` is one of these or nothing, `<it>` is a list of words and `{n}` takes a number, an app, a folder, a site or a text. With up to 20 ways for each line they spell out to about 51,300 phrases. `src/reader.rs` holds a request against them. `src/sift.rs` first leaves out the lines that cannot fit, by the words each line needs. It never leaves out one that fits. On 1,200 practice requests the cards took 1.7 ms on average on an x86-64 server and 15 ms for the slowest.

- A phrase has to fit from end to end. Only courtesy may stand around it, such as "please", "can you" or "asap". "Pause the music when the song ends" fits no phrase, and the model and its checks get it.
- One word of five letters or more may have one wrong letter, if it is no word Makase knows. Common slips in short words, such as "opn", are in a list. The name of an app may have a slip when only one app fits. Numbers and words such as "on", "off" or "left" are never put right.
- When two cards fit, the one with more words of its own wins. When that does not settle it, the box asks which one.
- If every part of a list fits a card, they become one plan, with up to eight steps. A list with parts for the cards and parts for the model is described [below](#lists-for-the-cards-and-the-model). Only one of them may open something or close the box, and that has to come last.
- A reason beside a request changes nothing. "Mute the sound, my head hurts" only mutes. So "the text is too small, turn off the wifi" only turns off Wi-Fi.
- "Move Spotify to workspace 4 and make it full screen" is about Spotify in both parts.
- "It" is the thing the part before names. Where that is no window, "it" is never the window in use. "Pause Spotify and close it" closes nothing. The same goes for a remark. "Spotify is annoying, close it" closes Spotify, and "this wallpaper is boring, next one" is no song.
- Two parts about one window that take each other back, such as "minimize this and then bring it back", are left to the model. Full screen comes last in a list.
- "Don't close it, just minimize it" minimizes. What is forbidden has to be about "it" or this window. "Don't open Firefox" alone is not for the cards.
- If no phrase fits, the request is put into plainer words and held against the phrases once more. Short forms of a chat are written out, so "n" is "and" and "move this 2 workspace 4" is read, but the "n" of "super shift n" stays a key. "I want the bar hidden" becomes an order. Two sentences without a mark between them are taken apart when one is a remark and the other an order, as in "phone is ringing mute it". What is found that way always has to be read first.
- A phrase with `ask` leaves one value empty, and the box asks for it. "Rotate the screen" gets "Which way?", and "do not disturb for a while" gets "For how long?". "Which size?", "How many Hz?", "At what time?" and "Which city?" come the same way. These are looked at when nothing else fits. [The next request](#the-answer-to-a-question) may be the answer.
- When nothing reads a request, `src/reader.rs` drops what says where somebody sits, what it is for or what is about to start, and reads the rest once more. "On a call in two minutes, mute the speakers" mutes. A remark such as "too many windows" or "delivery guy is at the door" goes the same way. One word can be for every part of a list, as in "wifi, bluetooth, both off".
- Some wishes name a thing by what somebody did or is about to do. "I copied something earlier and need it back" opens the clipboard history, and "I need somewhere to type" the editor.
- What still fits no phrase is read by its words in any order. `src/gist.rs` does it for windows and `src/wish.rs` for the look. Every word has to be for the card or be one that says nothing, such as "please". The reason behind an order is left out first, as in "night light off, it looks weird". One word more, and the model gets the request. Such a reading is never a clear order, so its plan has to be on screen before the first Enter.
- "Put Spotify on workspace 5" moves its window there. When it is not open, Makase goes there and opens it.
- "The window I opened before lunch" says which one. Makase cannot tell, so it does not take the end for a remark and change the window in use.
- "My email" opens the mail app. Without one it opens the mail web app that is installed, such as HEY, or else Gmail. With two mail apps Makase asks which one, unless one is set for mail links.

`tools/words-check.py` holds the cards against the 2,189 labeled requests of `train/` and spells out the phrases. A card that answers a labeled request differently needs a reason in that file. It also changes one word in each of them and checks that no other card answers. CI runs it.

What the user types is never changed by a card. Cards know the names of installed apps. Only the card for a window by its title looks at titles.

### Lists for the cards and the model

"Open firefox and set the gaps to 12" has one part for the cards and one for the model. `reader::mixed` takes such a list apart.

- The model reads the whole list first. When it is sure, leaves nothing out and has what the cards read, its plan stays. Otherwise the cards take their parts, and the model gets each other part alone. It was never taught the cards of 0.7.0 and later, so for a list with one of those it only gets the parts.
- A part that nothing reads, a question, and an order with a value missing have no place in the plan. The box names them as left out, and the plan takes two Enters.
- A part with "it" or "them", or one that says when or what not, is never read alone. Then the list goes to the model whole, as before. A card that reads all of such a part may have it, as in "set the gaps to 12 and do not disturb until 5".
- In a plan made from the parts, what needs the screen or closes the box comes last, whoever read it. Two parts about the same thing make no plan this way.
- A question or a refusal at the front of a list is still answered alone. "What's the weather and turn off bluetooth" says nothing about Bluetooth.

### Which Enter

`src/enter.rs` works out how many times Enter has to be pressed from two things: how clear the request is and what the change costs.

| | Undo reverses it, or nothing is lost | It cuts a connection, loses something, installs something or wants a password |
|---|---|---|
| A phrase fits word for word | One Enter, at any time | Two |
| A looser phrase fits, or one word was put right, or the model's plan covers the request | One Enter, once the plan was on screen for 400 ms | Two |
| A guess | Two | Two |

- A plan with more than one step, one that replaces a key, one that came back changed, and one for which the box closes first always have to be on screen for 400 ms.
- Some cards ask for more than the table says. Closing a window takes two, and the brightness has to be read, because not every screen says how bright it is.
- A change of the `confirm` tier in `src/policy.rs` takes two whatever a card says.
- An event with `"once":true` is for a plan that the first Enter applies, also when it came up to one second before the plan. The box then runs `makase apply <id> --unread`. That works out the way back first. If there is none, it changes nothing and sends the plan back to be read.

### What the box does around a change

Each plan has `leaves`, which is one of three words. A box from before 0.7.0 goes by `hides`, which is true for `first`.

- `stays`. The box stays and says what was done.
- `goes`. The plan opens something or goes to a window. The box starts it, keeps the keyboard for 300 ms and then closes. Many people tap Enter twice, and the second one would land in the new window. In a virtual machine 600 pairs of taps, 90 to 250 ms apart, opened one thing each and none reached the new window.
- `first`. The plan needs the screen or puts up a menu. The box goes empty, keeps the keyboard for 300 ms, closes, and then the plan starts. Escape calls it off in that time. A plan that took two Enters has had its second one and starts at once. Before, the second tap picked the first line of the clipboard history, which was pasted into the window below. These 300 ms are time the user waits.

If such a plan fails, the box comes back by itself. Somebody may be typing in another window by then. So in that box no plan is applied before it was on screen, and a plan that changed takes two Enters. Opened by its key, it is a box like any other.

### Who gets the keyboard

While the box is open, Hyprland gives the keyboard to no other window. When it closes, the window from before gets it back. So "open firefox" would leave the keyboard where it was. A plan that opens a window or goes to one starts `makase focus-new`, and a change to another screen or an undo that brings a window back starts `makase focus-screen`. An app you name that gets full screen or maximized gets the keyboard the same way, because Omarchy lets the window with the keyboard take over the full screen. Undo gives the keyboard back to the window that had it. They wait for the box to be gone, put the keyboard where it belongs, and stop. They give up after 10 seconds, or when the user has gone to another window by then.

### Windows and workspaces

"This window" is the one that was in use when the box opened. The plan has its address, process and class, and `apply` looks for all three again. If they do not fit, nothing happens. Hyprland says `ok` also for calls that do nothing, so each change is read back.

A tile has its place from the layout, so "center this window" lets a tiled one float first. The plan says so, and undo puts it back among the tiles.

The title of a window comes from an app or a web page. The box shows it on a line of its own, cut to 80 letters and without control letters. One card reads titles. "Go to the window with the map" is held against the titles of the open windows, and all it does is go to one of them. So a title can lead to the wrong window and to nothing else. Without a match Makase says so. "The window with the music" goes by what kind of app it is, and "where did my terminal go" to the terminal used last.

"The window on the left" is the one window that reaches farthest to that side of the screen. If no window is alone there, Makase says so and changes nothing. "The left screen" goes by where Hyprland has the screens. In "the other desktop where the recipe was" the end only tells that workspace from this one, and Makase goes back to the last one, with a warning. "Close the windows on this workspace" leaves the other workspaces alone, and it cannot be undone.

`src/pair.rs` reads two things side by side, as in "notes on the left, browser on the right". If both are open, they are moved. Otherwise Makase opens both, the left one first, and the layout decides where they land. Nothing checks that afterwards. Two things that are not both apps, as in "the pdf and the essay side by side", are taken for the windows that are open, and that plan is a guess. "Calendar" in a pair is Google Calendar, because the calendar panel cannot stand beside a window.

"Show my screen on the projector too" and "stop mirroring" run `omarchy hyprland monitor internal mirror`. Both take two Enters, as a screen can go dark. With no second screen, or on a computer with no screen of its own, the box says so before Enter. "Stop mirroring" when nothing is mirrored gets "Mirroring is off already.", and a second "mirror my screen" gets "The screens show the same already." Nobody has tried them with a real second screen. Makase does not make tabs of windows and puts none in a corner. It says so, with the key where there is one.

Undo puts a window back to its size, place, screen, workspace and mode. It cannot tell whether the user moved the window in the meantime. If a window was closed since, undo says so once, and the rest of that change can still be undone.

Minimizing works on Omarchy 4.5 only where the workspace floats. Elsewhere the box says so before Enter and what to type. On 4.6 it needs the dock to be on. The power panel opens only on a computer with a battery, and the box says that too.

### Opening things

Apps come from their desktop files, as in Omarchy's own list. `src/data/nicknames.tsv` has 1,052 lines with what people call an app, and `src/opening.rs` takes a request for several things apart into names. An address is opened by `omarchy-launch-browser`, and a folder or a file by `xdg-open`. Each name or address is one argument of a program, so nothing in it reaches a shell. "Search for {text}" opens Google and "search youtube for {text}" opens YouTube. About 40 more sites, such as Google Scholar, Amazon and Wikipedia, get the words in their own search. For any other site Google gets them, and the plan says so. "Open word" opens LibreOffice Writer and says that Word is not on this computer. Makase cannot search for the user's own files. "Find the letter from the bank" opens the file manager, and the plan says that Makase does not search. "Search my files for" and the like go the same way.

"Find me a good soup recipe" is a search of the web too. A folder by its name is looked for in the home folder and one level below the folders of Omarchy, such as Documents and Music. If it is not there, Makase says so. "Open a terminal in my projects folder" starts the terminal there, and "open google scholar in a new window" gives the site a browser window of its own.

`told` in `src/opening.rs` reads one thing with a sentence around it. "Where did my browser go, bring it back up" goes to the window that is there. "Open my bank, rabobank.nl" opens the address. "What is the capital of Peru, look it up" is a search of the web. A list of words says what may stand around the thing, and any other word leaves the request to the model.

### The screen and the sound

The size, the rate and the turn of the screen come from what Hyprland says the screen in use can do. A value it does not have gets the list of those it has.

A wrong one can leave the user with nothing to read, so the change goes back by itself. Before anything changes, Makase starts the systemd timer `makase-screen`, which runs `hyprctl eval` with the old values after 15 seconds. Without the timer nothing changes. Then the box asks "Keep this?". Enter on an empty line, "yes" or "keep it" runs `makase keep <id>`, which stops the timer and saves the change. Escape goes back at once. Who types something else still reads that the screen goes back, and in how many seconds. No settings file has the new value before that, so a reload of Hyprland brings the old one back too. After a change that failed the timer stays for its 15 seconds.

- On Omarchy 4.6 `keep` writes Omarchy's own file for the monitors. On 4.5 it writes a marked line in `monitors.lua`.
- While a change can still go back, no other change of the size, the rate, the turn or the scale runs. The old values would take that one back as well.
- When nobody kept a change, or somebody set the screen another way since, undo says so and changes nothing. The next undo is for the change before it.
- Such a change is never part of a list. A size and a rate go together, as in "1080p at 60 Hz".
- The size of the cursor is a marked line in `looknfeel.lua`, and undo puts the old size back.
- `src/values.rs` reads a request about such a value by its words in any order, as in "too bright, go down to 40". It writes the plain order that a phrase already has, and it needs to know every word.
- `src/level.rs` reads by how much something should change: "turn up the volume 20", "a bit quieter, maybe 10 less", "half the gaps". The volume and the gaps go up or down by that much. For the rest the plan has the value it comes to, worked out from the one there is now. A number right behind the way is by so much. One behind "to" or a comma is how it should be, as in "too loud, 15". When that is no way down from here, it is by so much as well. "Turn up the volume 80" at 40% can only be to 80%.
- "Mic to 80" and "lower my mic" set the level of the microphone with `wpctl`, and Makase reads it back. A step is 10%. Omarchy has no command for it, so the card does it itself.
- The size of the text as a percentage is one of its usual size, 12. "Text at 125 percent" is 15.
- The light of the keyboard only goes by steps, and a request with a number gets a sentence that says so.
- "Mirror my screen" and "extend it" use Omarchy's command for the laptop screen. Without a laptop screen or a second one it fails, and Makase says why before Enter. Undo reads from Omarchy's own flag how it was. "Turn the laptop screen off" and "on" work the same way.
- `src/monitors.rs` finds another screen by its name: "the external monitor", "the tv", "the dell", "HDMI-A-1". The size, the rate and the turn are then for that one, and the plan names it. This was not tried on a real desktop with two screens.
- The size of the text is for every window. When the request names one app, the plan says that the change is everywhere.
- "Play music on the TV" switches the output that fits the name, and reads back which one is in use. If two fit, the box asks which one.
- "Use the usb mic" and "they hear me through the webcam, use the headset mic" do the same for the microphone.
- "This screen is a torch" dims it and "the screen is upside down" puts it upright. "Back to normal" is 70% for the brightness and 50% for the volume. Both numbers are a choice of ours.
- `keep` says that it was too late when the timer is at work by then, whatever the screen shows at that moment.
- If Makase is killed in the middle of a change, the screen goes back, but the journal may not know of it. A later undo then takes back the change before it.

### Timers

"Do not disturb for an hour", "shut down in 20 minutes" and "wake me at 7" are `src/timers.rs`. The first two are systemd user timers named `makase-quiet` and `makase-shutdown`, and the last is an Omarchy reminder. They wait for a time of day, because a count of seconds stands still while the computer sleeps. A restart or a logout ends them.

- `makase-shutdown` does nothing when it is more than 60 seconds late. Whoever woke the computer up is at work then. Undo, "don't shut down" and "cancel the timer" stop it. It also asks `makase ends makase-shutdown` first, and the computer stays on when the Makase that is there by then does not know that. So a shutdown that was set before going back to 0.6.1 or 0.7.0 does not happen, because nothing there could call it off. Call it off first all the same, as the timer stays in the list of systemd until its time. Do not disturb still ends by itself after going back.
- `makase-quiet` does nothing when somebody has turned do not disturb off or on since. When a restart took the timer away, the next session says once that do not disturb is still on. It counts as said when the sentence is on its way to the box, and not before. When a new timer was set in between, its note stays and nothing is said.
- Undo of "turn off do not disturb" brings its end back as well, if that is still to come.
- A plan for "07:00 tomorrow" that waits past midnight comes back as one for "07:00", and so does the sentence for when it is done.
- Both timers and the clock times in the box follow a change to summer time and back. "For an hour" is an hour, and "until 7" is 7 on the clock.
- `makase setup --remove` calls off a shutdown that is set, and turns do not disturb off if it was to end by itself. It says both.
- `quiet.json` and `airplane.json` in the state folder say that Makase turned do not disturb on, and which radios were on before airplane mode. Turning airplane mode off turns on only those. Once all of them are on again by hand, the note is gone.
- "The timer" is whatever is set: a shutdown, the end of do not disturb, an alarm or a reminder. "Cancel the timer" ends the one there is, and the plan names it. When there are several, the box asks which one and shows up to six of them as rows. "Cancel all timers" ends every kind, and undo sets them again. "Cancel the alarm" and "cancel the reminder" never touch a shutdown. "What timers do I have" lists all of them with their times.
- Omarchy counts a reminder in whole minutes from now. Makase gives it the count that ends within the minute asked for, so an alarm for 7:00 comes between 7:00:00 and 7:00:59.
- A reminder that is changed, or that undo sets again, gets its timer from Makase and not from Omarchy's command. It goes off at the exact second and does what Omarchy's own does. It has a name like Omarchy's and its text in the same folder, so `omarchy reminder show` and `omarchy reminder clear` treat it the same. Undo uses the old name again. So several changes of one reminder go back one by one, and "the 20 minute timer" is still called that.
- Undo says that a reminder or a shutdown is not set any more when it came by now or somebody took it out. It says "Reversed" only when it reversed something.
- `timers.json` in the state folder notes a shutdown and each alarm, with the time and when the user's systemd started. After a restart or a logout systemd has neither of them, and the next session says so once. It says nothing when the time had come before the new login, because then it went off or the computer was off. An alarm that somebody cleared with Omarchy's own command, with no box opened before the restart, is told as lost too.
- A reminder can be up to 400 days away, as in "remind me friday at 2pm" and "in 3 days". With no hour in the request the plan takes one by the part of the day, such as 9:00, and shows it. More than a day away it is the card `remind.on`, with a timer that Makase sets on the clock. `timers.json` keeps its text too, and setup sets it again at the next login. One whose time passed while the computer was off comes a minute after that. A test without a desktop covers the restart. Nobody has tried it on a real one.
- "Add 5 minutes to the pasta timer", "move the reminder to 6pm" and "cancel the dentist reminder" change a reminder that is set. The name, the length or the time says which one. Makase finds it in `omarchy reminder show --json` and stops its systemd timer, because Omarchy has no command for one alone. The plan says which one it is and when it comes then. When several fit, nothing is planned and the box asks which one. One whose text is the name and no more comes first, so "tea" is not "green tea". "Set the pasta timer to 10 minutes" changes the one that is set, and sets a new one when there is none. The new one is set before the old one goes, and undo sets the old one again. Such a plan has to be on screen before Enter applies it.
- The plan for the trash says how many files go, and comes back changed if that number did.
- Do not disturb and a shutdown can get more time, and the box tells when they end.
- A reminder can be hidden by the screensaver, and the computer has to be awake. So "wake me" is a weak alarm, and the plan says so.

`src/remind.rs` reads a new reminder or timer without the model, such as "1h20 timer, render", "5 minutes before 10:30", "timers for 5, 10 and 15 minutes" and "pomodoro: 25 work then 5 break". It runs after the cards, and its words have to fit from end to end. An order inside the text, such as "and mute the sound", leaves the request to the model. The plan shows at what time the reminder comes. Two kinds of requests get more than that.

- **A condition.** "Remind me at 4 if Sam has not called" plans the reminder, and the plan says that it comes in any case. With the condition in front, as in "if it rains remind me to close the window", nothing is planned and Makase says that it cannot wait for that.
- **An order with a time.** "Turn on the night light at 9" changes nothing. Makase says that it cannot do this later, and what to type to do it now.

### The session

A one-shot `makase ask` starts a process, maps the model file, loads the saved prompt state and builds the grammar, all for one request. A session does those once, as the box opens, and each request after that costs only its own words and the reply.

```
makase session
{"op":"ask","seq":1,"text":"move the bar to the bottom"}
{"event":"proposal","id":"18a3f0c2","tier":"apply","summary":"Move the bar to the bottom","detail":"omarchy bar position bottom","replaces":null,"changed":false,"hides":false,"seq":1}
{"op":"quit"}
```

One JSON object per line goes in and one event per line comes out. The events are the ones `ask` prints, with the request's `seq` added. With `"rows":3` in the request, a `matches` event with the same number comes before the answer. See [rows while typing](#rows-while-typing). The box counts its requests and drops any answer whose number is not the last one it sent, so an answer to text that has since been edited never reaches the screen. A request with a newer one already waiting behind it is not worked out at all, and one that is overtaken stops where it is. Both get `{"event":"skipped"}`.

- `{"op":"pick","seq":4,"of":3,"row":1}` asks for the plan of a row, by its place in the rows that came last. `missed` tells the session about a request for [the list of failed requests](#the-list-of-failed-requests), and `go` and `drop` are for [the plan while typing](#the-plan-while-typing).
- `"asks":true` in an event says that the next request may be the answer.
- A plan waits in the state folder until Enter. It may hold what somebody typed, so it goes with the next answer that is no plan, and when a session starts.
- A session only plans. It has no op that applies or undoes, and it refuses the typed undo phrasings. `makase apply` and `makase undo` stay processes of their own, started by Enter, because they must outlive the box.
- A line may be 16 KB long. A longer one gets an error event and the session reads on from the next line.
- The session ends on `quit`, when its input closes, or after 120 seconds with nothing to read. The box sends `quit` after 60 seconds without a request, which gives the model's memory back, and starts a new session with the next request.
- A request and its further letters share one look at the desktop, for one second at most.
- Before each request it looks at the list mark and at the model file's size and date. A new theme or font means new lists and a new grammar. A new model file is loaded after the same checksum test `ask` makes.
- When the session ends, a command with [the limit of 10 seconds](#questions) that still runs is stopped with all it started, such as `df` on a network drive that is gone. That is so for SIGTERM too, which is how the box ends it. SIGKILL leaves such a command behind, and so does one without a limit, such as the list of Omarchy's commands.
- When the model is missing, the session goes on without it. What the cards read gets its plan. A request for the model gets an error while it is being typed. When Enter asks for it, the session prints the `setup` event with no `seq` and ends. The box then sends the request to `makase ask`, which starts the download.

The context holds 512 tokens where it held 4,096. A prompt of about 175 tokens and a reply fit in that with room to spare, and the shim makes a larger context, up to 8,192 tokens, for a prompt that does not. The model sees at most 4,096 tokens of theme and font names. Past that the shortest font names are kept until the room is full, so widths and weights go first and themes last. A request for a font that was left out can be told that it is not installed. When a list changes, the saved prompt state is kept up to the first name that differs, in steps of 256 tokens, and only the rest is read. After the first request the evaluated prompt prefix stays in the context. The shim cuts the context back to the prefix with `llama_memory_seq_rm` before each request. LFM2.5, the model of 0.3.0, has convolution layers whose state cannot be cut back that way, and the call returns false for it. For such a model the shim keeps a copy of the prefix state in memory and loads it back with `llama_state_set_data`.

### The plan while typing

The box does not wait for Enter to ask. After every key it sends the text to the session, marked as a version that is still being typed, and the plan appears under the text. The session only plans, so nothing on the desktop changes while you type.

Through 0.5.1 the box waited 100 ms after each key and then asked. That wait was most of the time from the last key to the plan. Now the session decides how long each version can wait. `src/typing.rs` has the rules.

- What a card reads is planned at once, and nothing of this list is for it.
- When the last word is a known one, the version is worked out at once. So is one that needs no model, such as the name of a theme, a slash command or "a bit more" after a change.
- When the last word is only the start of a known word, or one like "the" after which more has to come, the version waits 100 ms for the next key, as every version did in 0.5.1. Meanwhile the model reads the request with that word written out, "move the bar to the bottom" for "move the bar to the bott". Its reply is kept and nothing is shown. When the word is there, so is the reply. A key that fits what the model reads does not stop it. Any other key does, and so does the end of the 100 ms. Words that need no model are never read ahead. After a word in no list nothing is read ahead either, as the request may be in another language.
- The word is the most frequent one in the training phrases that starts that way, or else a word of an installed theme or font. `src/common.txt` has the list and `train/common.py` writes it.
- A word that no known word starts like, such as the name of an app, could be over at any letter. It waits 100 ms too, or not at all when there are more than 150 ms between two letters.
- When the letters come less than 110 ms apart, or faster than the model gave its last reply, every version waits 100 ms and the model does not read ahead. Most of that reading would be for nothing, because the next key comes before it is done. A session starts out this way, until the keys show that they are slower. One long pause does not count as slow typing.
- A space behind a word does not stop the model. The request is the same with it.
- Enter ends the wait. The box sends `go`.

These rules decide when a version is worked out and never how. No version waits longer than it did in 0.5.1. The 100 ms count from when the key came. When it came while a command of Omarchy's ran, they count from the last time the session looked, which is earlier.

`tools/typing-check.py <binary>` types into a session at random, with wrong letters, jumps and Enter, and compares every plan it shows with a fresh request for the same words. CI runs it on both processor types.

The session keeps the 64 replies of the model that were used last in memory while it runs, by the text and the grammar they were made with. The parts of a list are among them, so "gaps 12" is read once while you type the rest of the list. New lists or a new model empty that memory.

A box that is older than its program does not mark its requests, and they are worked out as they come. A program that is older than the box ignores the mark and answers after every key, for about 1.4 times the processor time of 0.5.1. The plans are the same either way.

- Enter applies the plan on screen only when the plan is for the exact text in the box. [Which Enter](#which-enter) says how many it takes and how long the plan has to be there. An Enter that is too early leaves the plan on screen and the box says to press it once more. The next one applies it.
- An Enter that comes before its plan counts for one second, for the words it was pressed on, and only for a plan with `once`. For any other plan it is forgotten, and it is never the first of two. A key that changes the text, Escape, and an answer that is no plan drop it.
- The 400 ms count for every plan without `once`, also one that Enter asked for and one that took the place of another because the desktop had changed.
- A menu, a panel, a screenshot and the lock are such plans, as the box closes before they start. So two quick taps right behind the last key open none of them. That is on purpose, because the second tap could land in the menu.
- Two presses have to be at least 400 ms apart, so a double tap does not confirm anything.
- A held Enter counts once. The key repeats about 30 times a second, and through 0.4.2 the repeats could ask, confirm and apply in one go.
- An edit drops the plan on screen. Only a space at the end leaves it, until the first Enter on it. A plan for other words than the box holds is never applied.
- Enter while the answer is still on its way turns that request into the one Enter asked for. The box does not ask twice.
- Text shorter than three characters and the undo phrasings are not sent ahead.
- A key typed while a request runs stops it. The session looks for a newer request after every operation of the model. When the words that are left are too short to ask about, the box sends `drop`, and that stops it too. The fixed part of the prompt is always read to its end, because the next request needs it. A command of Omarchy's that has started runs to its end too. Of the requests that came in meanwhile only the newest is worked out.
- A session that left because nothing was typed for a minute is started again by the next key.
- There is no preview without a session. When the box has fallen back to `makase ask`, Enter asks and a second Enter applies.

`tools/check-plugin.py` reads the QML for these rules and fails if Enter can reach `apply` around them. `tests/box/test_box.py` loads the real `Makase.qml` in Qt with stand-ins for the Quickshell parts, sends it key events and checks what it would run. A script has typed into the box on the test laptop.

A box can be closed while a change runs and opened again before it ends. The change and the new request are then kept apart. When the old change ends, one line below the plan says how, with the request it belonged to, and the words in the box and their plan stay. An Enter on the new plan waits for the old change, and Escape calls it off. A typed undo waits too. If the change it waited for was not made, the box shows that and does not undo, because `makase undo` would reverse an older change. The same goes for an undo typed in the box that showed the failure. Typed once more, it is meant. A plan that comes back because the desktop changed keeps the doubt it had.

A screenshot, a menu, a panel, the About window, the screensaver and the lock screen need the screen to themselves. Through 0.5.1 the box stayed open until the change was made, so it was in every full screenshot and lay over the menu. Since 0.6.0 the box closes first for a plan with one of these in it. See [what the box does around a change](#what-the-box-does-around-a-change). Its window goes empty first and is gone 100 ms later, because Hyprland fades out a closed window with what it showed last, and a fast screenshot tool caught the box in that fade. The box then has nowhere to say "Done". If the change fails, or the desktop changed since the plan was made, the box opens again with the words selected and says why. `policy::needs_the_screen` lists the commands.

On the i7-1185G7 laptop, 10 requests typed twice into `makase session` by a script, with uneven gaps between the keys:

| A key every | Build | From the last key to the answer, median | 9 in 10 within | Processor time per request |
|---|---|---|---|---|
| 80 ms | 150 ms wait, nothing stopped | 193 ms | 350 ms | 360 ms |
| 80 ms | 100 ms wait, old work stopped | 147 ms | 303 ms | 572 ms |
| 180 ms | 150 ms wait, nothing stopped | 192 ms | 565 ms | 3470 ms |
| 180 ms | 100 ms wait, old work stopped | 148 ms | 347 ms | 3283 ms |

Asking after every key, with no wait, took about 15 times the processor time at very fast typing.

The rules above alone against 0.5.1, before the other changes of 0.6.0 were added, with requests typed into `makase session` by a script, each into a session of its own. The time is from the last key to the plan, and for 0.5.1 it has the 100 ms the box waited. Each cell is 0.5.1 first and the new rules second.

| A key every | Requests | Median, x86-64 | Median, ARM | Processor time, x86-64 and ARM |
|---|---|---|---|---|
| 60 ms | 21 | 152, 150 ms | 172, 170 ms | 1.04 and 1.02 times |
| 80 ms | 21 | 156, 155 ms | 177, 178 ms | 1.03 and 1.00 times |
| 100 ms | 21 | 157, 148 ms | 179, 161 ms | 1.04 and 1.05 times |
| 120 ms | 21 | 145, 101 ms | 161, 103 ms | 1.10 and 1.08 times |
| 150 ms | 21 | 144, 2 ms | 158, 2 ms | 1.05 and 1.02 times |
| 180 ms | 63 | 152, 2 ms | 166, 2 ms | 1.03 and 1.07 times |
| 120 ms | 18 with app names, slips and reminders | 149, 142 ms | 184, 179 ms | 1.06 and 1.12 times |
| 180 ms | the same 18 | 148, 34 ms | 182, 84 ms | 1.00 and 1.11 times |
| 120 ms | 10 in other languages | 163, 152 ms | 211, 190 ms | 1.16 and 1.14 times |
| 180 ms | the same 10 | 164, 66 ms | 209, 128 ms | 1.08 and 1.19 times |
| 130 ms, uneven | 16 | 137, 40 ms | 165, 74 ms | 0.95 and 1.06 times |
| 180 ms, uneven | 16 | 143, 2 ms | 160, 2 ms | 0.88 and 0.92 times |

These ran on GitHub's servers, the first six rows on an Intel Xeon 6975P-C, the others on an AMD EPYC 9V45, and ARM on a Neoverse N2. No laptop has run them. "Uneven" is typing in bursts, with stops inside words and wrong letters taken back.

An earlier version read ahead for everybody who left more than 60 ms between two letters. It made up for that by letting half a word wait 140 ms. Its median at 80 ms a key was 4 ms, but it took 1.35 to 2.2 times the processor time of 0.5.1 with a key every 65 or 80 ms, and up to 1.95 times for other languages. A request that ended in half a word came about 40 ms later than in 0.5.1. With a wait of 100 ms and a limit of 100 in place of 110 ms, other languages still took up to 1.31 times.

All of 0.6.0 against 0.5.1, typed into `makase session` in the same way. Medians from the last key to the plan, for 10 requests for one change and 8 lists of changes. Here [the faster sums](#the-sums) and [reading the parts of a list first](#what-the-binary-reads-itself) count too.

| A key every | One change, AMD EPYC 9V74 | One change, ARM Neoverse N2 | Lists, EPYC 9V74 | Lists, Neoverse N2 |
|---|---|---|---|---|
| 80 ms | 151, 131 ms | 181, 134 ms | 407, 168 ms | 511, 171 ms |
| 120 ms | 150, 101 ms | 170, 101 ms | 417, 104 ms | 521, 105 ms |
| 180 ms | 151, 2 ms | 160, 3 ms | 416, 17 ms | 505, 3 ms |

For these 0.6.0 used 54 to 76% of the processor time of 0.5.1 on the EPYC and 43 to 69% on the Neoverse.

### When a change is done

Many of Omarchy's commands go on after their change is made, with a notice or a redraw. Since 0.7.0 Makase says "done" once it sees the change, and not when the command ends. `is_made` in `src/apply.rs` and `is_turned` in `src/outside.rs` know where to look: the sound server for a mute and a volume, the file of the shell for the place of the bar and the dock, Hyprland for the corners and the gaps. A command that is not listed there is waited for to its end, and so is do not disturb.

The steps of a list run at the same time when each is about another part of the desktop: the sound, the night light, Hyprland, or the bar and the dock. All other lists run one step after the other. The visibility of the dock counts as part of Hyprland too, because the blur behind the dock is a file that Hyprland reads. When one step fails, the others are taken back.

Omarchy's command for the mute does nothing within 250 ms of the last time and still ends well. So Makase takes a mute back no sooner than that.

"Done" for the place of the bar means that the shell has its new file. The bar moves a moment later.

### When the box is taken away

Some changes take the box with them. Omarchy starts its shell again for a new font, and on 4.5 a change of the bar or the dock loads the plugins anew. The change itself goes on.

- `apply` and `undo` write how they ended to `told.json` in the state folder. The next box asks `makase told` for it, opens by itself, and says "Done" or what went wrong. That takes 4 to 5 seconds after a new font. News older than 20 seconds is dropped, and closing the box with Escape before that means that none comes back.
- Omarchy 4.5 writes the new `shell.json` in `/tmp` and copies it into place. A shell that reads it in the middle finds it empty, closes every plugin and at times saves its defaults over what the user had. Makase has that file written in the folder it goes to, so that it is there in one step. Omarchy 4.6 does that itself.

On 4.5, Escape during a change of the font is not heard once the shell has stopped, so the box comes back once all the same.

### The window it opens in

Most of the time from the key to the box went into making a window. So `Service.qml`, which is always loaded, keeps an empty one in `Kept.qml`. The box is still loaded at each opening and unloaded at each closing. Its contents move into the kept window and out again, and nothing from the last opening stays.

While it is empty the window is see-through and lies in Hyprland's background layer, over the wallpaper and under everything else. It asks for no keyboard focus, its click area is empty and it reserves no room.

It also tells Hyprland that nothing of it can be seen, with `HyprlandWindow.visibleMask`. Hyprland then leaves it out when it draws. Before that, Hyprland blended an empty picture as large as the screen into every frame. While something else moved, that was 4 to 20 percent more processor time in a virtual machine without a graphics chip. Now it is the same as with no kept window, on an EPYC 7763, a Xeon 8573C and a Xeon 6975P-C.

When the window is made again, the new one waits 1 ms until the old one is gone. Quickshell otherwise goes on sending the visible part for the old window, and Hyprland draws the new one in every frame.

The box makes a window of its own, as it always did, when the kept one does not fit.

- The kept window is on another monitor than the user, or Hyprland has not yet confirmed its size and scale.
- A fullscreen window is on the screen, or one that fills it beside the bar, which Hyprland counts as fullscreen too. Hyprland can hand such a window straight to the monitor. It looks only at the overlay layer to decide that, so the empty window does not stop it. But it then tells no other layer when to draw, and a box that moved into the kept window over a game did not come up at all.
- `Kept.qml` did not load. Setup runs all the same. A Quickshell without `visibleMask` would end up here, and the box then opens as fast as in 0.5.1. Every Quickshell release since 0.1.0 has it.

Up to 0.7.0 the kept window was not used on Omarchy 4.5, and letters typed 30 to 100 ms after the key got lost there. Now it is.

If the kept window draws nothing within half a second of the box moving in or out, the box goes to a window of its own and the kept one is made again.

The first opening on another monitor uses the box's own window. The second in a row there makes the kept window again on that monitor, in place of the own window that opening would have made. Three other rules were tried. Following the user to each monitor made every glance at the other screen cost as much as an opening. Moving at the first opening made the box slower than before for someone who uses it on two monitors in turns. Moving a second after the box had closed did the work of an opening once more, for nothing the user saw.

A file named `no-kept-window` in the state folder turns all this off. The shell reads it when it starts.

The kept window has a name of its own, `makase-kept`. A Hyprland layer rule for `makase` that blurs or dims would otherwise stay on the desktop with the box closed.

Medians of the kept window alone, before the other changes of 0.6.0 were added, on the Omarchy 4.6.3 image in a virtual machine with four processors of an Intel Xeon 6975P-C, without a graphics chip, on a 1280 by 800 screen. Four rounds of 12 openings each, where a table gives a range.

| | A new window each time | The kept window |
|---|---|---|
| The box is on screen in full | 289 to 306 ms | 91 to 99 ms |
| The same with animations off | 132 and 133 ms | 51 and 52 ms |
| The same with every core busy | 359 and 399 ms | 145 and 158 ms |
| It takes letters | 145 to 171 ms | 57 to 64 ms |
| "bar left", typed 25 or 50 ms after the key, arrives whole | 0 of 16 | 16 of 16 |
| Processor time of one opening and closing, shell and Hyprland together | 1176 to 1228 ms | 491 to 505 ms |
| Memory of the shell and Hyprland | 550 to 584 MB | 597 to 623 MB |

With everything in 0.6.0 the first row is 91 ms and the letters come through after 56 ms, on the same kind of machine. Part of the first row is Hyprland's fade, which a new window gets and the kept one does not. On a Xeon 6973P-C the opening that takes the kept window to another monitor cost 0.1 to 0.2 seconds more processor time than one of 0.5.1 on a 1920 by 1080 screen and 0.5 to 1.6 seconds more on a 4K one, once, because the processor draws every pixel there.

The same image also ran with a graphics driver, virtio with virgl, which hands the drawing to the host. With `direct_scanout` on, Hyprland gave a fullscreen game straight to the screen, with the kept window there and without it. A computer with a graphics chip has not been tried, and neither has the kept window on ARM.

### Requests that need no model

"nord", "switch to tokyo night" and "set the font to Hack Nerd Font" each name one installed theme or font and ask for nothing else. `src/fast.rs` looks the name up in the kept lists and builds the same action the model would have written. The model file is never opened. On the test laptop such a request takes 5 to 12 ms as a process of its own and under half a millisecond in a session.

Since 0.7.0 [the cards](#cards) read far more. They answer 476 of the 2,189 labeled test requests, which were written for the model. This section is about the names alone.

The rules lean towards leaving a request to the model, because a miss costs a few milliseconds and a wrong catch is a wrong plan.

- The whole request has to be the name, with at most a lead such as "switch to" or "set the theme to" in front and "theme", "font" or "please" behind.
- A second change, a key to bind, something to install or remove, a wallpaper or a question mark sends the request to the model.
- A font is only set when the request says "font". A name that is both a theme and a font needs the word "theme" or "font".
- A theme name of six or more characters may have one typing slip in it, if the slip keeps the letters: two neighbours swapped, a space missing or extra, a letter doubled or a double typed once, or an `i` for a `y`. "tokio night theme" is Tokyo Night. The slip has to fit exactly one name in the two lists.
- Any other wrong letter goes to the model. "tokyo light" is one letter from Tokyo Night and asks for something else. So do "rose pink" and "lost horizon".

The action goes through the same planner and policy as a reply from the model. `MAKASE_FAST=off` sends every request to the model, the ones for the cards too, which is how the model is scored by itself.

### Notifications

Omarchy's shell has had `dismissAll`, `dismissOne` and `showHistory` since 4.0.6 at the latest. The model was never taught them, and asked to clear the notifications it offered to clear the reminders. So `src/notices.rs` reads the words of the request before the model sees them, and the three commands are in `policy::LATER`, outside the grammar, the reply form and the training export.

- Every word of the request has to be known, or it goes to the model. Typing slips in the words that count are forgiven. "Clear the notifications from Slack" and "dismiss the Slack notification" ask for some of them. Makase has no command for that and says so.
- "Hide", "mute", "stop" and "turn off notifications" stay do not disturb, as the model was taught. So does everything else with "off", such as "take the notifications off", unless it is "off my screen". "Hide this notification" points at one and dismisses it. "Show notifications again" turns do not disturb off, and "show that notification again" shows the last ones.
- "Show notifications" can be read both ways. With do not disturb on it turns that off, as 0.6.0 did. With it off it shows the last ones.
- In a list, the parts about notifications are taken out and the model reads the rest. If it cannot do the rest, the box names that part and takes a second Enter. A bare "notifications" takes the verb right before it, so "hide the bar and notifications" is not about clearing them. "Clear and mute notifications" does both.
- What is listed behind a key to bind or the text of a reminder belongs to it and is left alone. When a list starts with a time or an event, as in "at login start Firefox and clear notifications", the part about notifications would have to wait too. Makase cannot do that, so it names that part as left out.
- Clearing takes one Enter and has no undo. Omarchy keeps what was dismissed and `showHistory` brings back the last six. By its source they come back without the buttons of their sender. A notification with the `transient` hint is not kept at all. Nothing deletes the history, and a request for that is refused.
- The command list of Omarchy does not say what its shell can do. So Makase looks for the function in the shell's own code and refuses the command by name when it is not there. When the code cannot be read, it runs the command and the shell answers. 4.0.6, 4.5.0, 4.6.0, 4.6.2 and 4.6.3 have all three.

`MAKASE_FAST=off` turns this off too.

### What the binary reads itself

The model was trained on requests in lower case with few typing slips, and it copies numbers better than it adds them up. `src/request.rs` does a few things around it, and checks the reply for a few things the model gets wrong with confidence.

- A request in capitals, or With Every Word Capitalized, is read in lower case. A path or a web address keeps its case.
- One typing slip in a word is put right when that makes exactly one common word: two swapped letters, a missing letter, one too many or a wrong one. "The rihgt" is the right and "brightnes" is brightness. It leaves alone any word the training requests use, however rare, paths, addresses, key chords, and the names of installed themes, fonts and programs. `src/real.txt` lists 8,128 words and program names that are one letter from a common word, such as muse, and those stay too. The program names come from Arch Linux and the AUR. An unknown word where a request names a program is most likely a name, so there only a missing letter or a swap is put right. The first letter of a word is not touched otherwise, because names are made that way. `train/words.py` and `train/slips.py` write the two lists.
- "Hey makase," in front of a request is left out.
- The time of a reminder comes from the request's own words: "an hour and 15 minutes", "1 hour thirty", "1,5 hours", "2h30m", "half an hour", "a couple of hours". A bare "in 5" is 5 minutes. It has to be whole minutes, from 1 to 2,879, which is as far as the end of tomorrow. When two times are there and the model's number is neither, Makase asks.
- The message of a reminder is a run of the request's words. When the model leaves out a word right beside it, as in "bring my gym" for "bring my gym shoes", the word is put back. Words that say a time, and small ones such as "the", are left out as before.
- A key for a script or a path, such as `~/bin/backup.sh`, is refused, because Makase cannot bind one. The model used to pick an app instead.
- A request that lists more than three changes, or whose reply does not hold all of its parts, is read part by part, up to eight changes. The model was trained to give three at most. When the reply to the whole is not expected to be the plan, the parts are read first, and the whole only if one of them is not clear. That is so with more than three parts, with one verb for all of them as in "turn off blur, shadows and animations", and with three parts where one gives a gap or an opacity as a number, because those are two settings each. A list with "remind" or a length of time in it, such as "in 5 min", is read whole first all the same, because the reply to the whole is used when it holds a reminder. A part it cannot read is named in the box, and a number that is in no reply means nothing is planned.
- A web app the request does not name is not opened. If the model answers "super+k for zathura" with a known site, the key gets the program the request names.
- A program that runs in a terminal gets one. `src/terminal.txt` lists about 75 of them, with the command where it is not the name, such as `spf` for superfile. A desktop entry on the machine still has the last word.

0.4.4 added checks on what the reply does, because the model always writes the nearest thing it knows.

- A shutdown, a restart, a logout and closing every window need words for them in the request, and no "do not" in front. `src/guard.rs` has the words. Since 0.6.1 clearing every reminder, resetting the bar and removing a theme need the name of the thing as well. A theme may be named in one word, with a dash, by its first word or with a typing slip, and the bar may be called a panel. It refuses a program at login when the request says to stop one, anything but a bar or clock setting, or the menu entry for the battery percentage, for "take X off the bar", and any change for "save this look as". "Turn it off" and "turn it on" are a question whatever the reply was. A keybinding is not checked, because making one does nothing yet.
- `src/fit.rs` reads which way a mute goes from the request's words. The plan keeps that wish, `audio input muted on`, and not the switch Omarchy has. The planner asks `wpctl` or `pactl` how it is now and runs the switch only when it is the other way. `apply` plans again, so a microphone muted by hand between the plan and Enter stays muted. When neither program answers, the plan says it may go either way and takes a second Enter.
- The same file turns the model's one dock switch into the four modes of Omarchy 4.6. They are in `policy::LATER`, a table of rules the model and the training data know nothing of. On 4.5 "turn off the dock" gets a sentence that offers "hide the dock", because that release cannot turn it off.
- A request with three parts, one of them a pair such as the inner and outer gaps, needs four settings, and a reply holds three. 0.4.4 read the whole and then each part. Since 0.6.0 the parts come first, as described above. The whole is still read when one part is not clear. Then everything in the reply to the whole has to be in the parts' replies too, or nothing is planned. A pair with the same value counts as one of the three changes.
- `src/clock.rs` writes a time of day in a reminder as "in 134 minutes" before the model reads the request. An hour without am or pm is the next one on the clock, and with "tomorrow" 7 to 11 is the morning. The day may stand away from its time, as in "remind me tomorrow to call Sam at 9". It reads "half past three" and "at 745" too. A second time behind "to", "that" or "about" is what the reminder says and stays as typed.
- `src/remind.rs` reads a reminder that does not say "remind", such as "tell me at 5". "Pasta, 11 minutes" has no such word at all and is read with its comma. Without the comma the plan is a guess and has a warning. The test files are scored without these two steps.

What a reply copies out of the request, such as a reminder's message or the name of a picture, is copied from what was typed and not from the version the model read.

The grammar lets the model write a number that is out of range, and the planner refuses it with the range. With only the allowed numbers on offer, "volume 250" came back as 25%. A value that is one of a few numbers, such as a scaling step, is refused with the list when the request names another number that no other part of the reply uses. The model stops at three digits, so "volume 1000" would still be 100%. The number is made whole again before the planner sees it.

On 752 hand-written requests typed in capitals 0.4.2 missed 151 and this misses 3. On 474 of them with two letters swapped it was 94 and is 7. Typed as they were written, 0.4.2 missed 8 and this misses 3. The 0.4.2 numbers are from an x86-64 build and the new ones from an Apple CPU. Of 477 with a letter missing, too many or wrong, which are in `train/typos.jsonl`, 0.4.2 missed 71 and this misses 11, both on an Apple CPU. The x86-64 release build misses the same 3 and 11. The aarch64 one misses 5 of the requests as written, where 0.4.2 missed 10, and 12 of those with a wrong letter.

### When it is not sure

The model always writes the nearest thing the grammar allows, so a request Makase has no command for becomes a plan for something else. On 150 real requests 0.4.4 did that 103 times. The shim now works out how likely the model held each token it wrote, out of every token there is and not only those the grammar allowed. A model that wanted to write something else shows up as doubt that way. The least likely token of the reply says how sure it was. `src/answer.rs` marks a plan in six cases.

- That number is under 0.9, and the plan does not simply repeat words of the request.
- The request says not to do what the plan does. "Don't lock the screen" planned the lock.
- The request only says what is wrong, such as "my wifi keeps dropping", and the plan is no remedy for it.
- A part of a longer request has no plan.
- The plan is about something else than the request names. See below.
- The request has more in it than the plan. See [what a plan leaves out](#what-a-plan-leaves-out).

The box writes the doubt above the plan, and such a plan takes a second Enter whatever its tier is. The saved plan keeps its own tier. A question or a refusal under 0.9 says it is not sure, too, because "that font is not installed" is no answer to a request about spelling.

The 0.9 was picked on 407 real requests, a set kept for that. There it warned about 77 of 241 plans, left about 8 wrong ones without a warning, and put a needless one on 22 of 166 right plans. On the hand-written sets 8 of 613 right plans get one. The sealed test below is the one to go by.

The model can be sure of a plan for the wrong thing. "Pin this window on top" moved the dock with a sureness over 0.9. Since 0.6.1 `src/about.rs` has a table of 55 things with their names, such as the dock, the borders or the last screenshot, and one of which things each command, setting and menu entry touches. A plan is a guess in two cases.

- One action touches nothing the request names, and the request names something no action touches.
- The request names notifications, one window or an old screenshot, and no action is for it. The model has little or nothing for these three and picks a neighbour. "The window" is not one window when the request is about corners, gaps, borders, blur, shadows or opacity, because those settings are for every window and people ask for them that way.

A request that names nothing in the table, such as "make it cozy", is left to the other checks. So are keybindings, reminders with a text, programs at login, and things that are installed, removed or pinned by name. The check put no mark on the right plans of the 2,189 test requests and of 22,540 training phrases. The first drafts did, so the table was tuned on them, together with 1,800 requests kept for validation. How often it marks a right plan on requests it was not tuned on has not been measured.

### Requests about something else

The words of the desktop also fit other things. "Mute everyone in the meeting" has the word for the sound, and "make the font on slide 4 bigger" the one for the text. `src/cover/elsewhere.rs` looks for a person, a page, another device or something that was closed, before the cards and the model. Each rule needs the verb and the other thing in the same part of the request, so "mute the sound, everyone in the meeting can hear it" still mutes. Such a request gets one sentence and no plan. In a list with an order for the desktop it gets the same, and the sentence asks for the rest alone. "Skip the ad" and "dim the lights" may mean either, so they get a plan with a warning.

### A second question to the model

`src/pick.rs` can ask the model once more when its first reply is a refusal, a question or unsure. It gets five titles of cards with numbers and answers with a number, a number and a value from the request, or `none`. Only a model file with `makase.pick` in its header is asked. No released file has it, so nothing of this runs yet.

- `src/alike.rs` picks the titles by shared words. A card with a value is shown only if something in the request fits there.
- A plan from a pick always carries a warning and takes two Enters.
- There is no pick when the request has a "don't" or a "not" in it or is about another time. There is none either when the model gives its choice a chance below 0.50.

### What a plan leaves out

`src/cover.rs` holds the whole request against a plan of the model. Every thing the request names, every way it points and every number in it has to be somewhere in the plan. What is left over makes the plan a guess, and the box names it where it can. It warns when

- the request speaks of another screen, a time, a condition or all windows, and the plan does not,
- the request says "don't", or points the other way, or says how things are already,
- a plan that could surprise somebody, such as full screen mode for the whole desktop, has no word in the request that asks for it.

`src/cover/asked.rs` looks at the rest of the words. A plan of the model is sure only if words of the request name its thing, its way and its value. Every other word has to be for the plan or for the sentence around it. An order that went into the text of a reminder, or a sentence the plan dropped, gets a warning that names it. So "remind me in 10 minutes to turn off the wifi" can be sure and "remind me in 10 minutes to stretch and dim the screen" is not.

Four more things get a warning.

- "It" in a list is done for something else. "Put the bar on the left and make it transparent" came out as a see-through look for every window.

- The plan does something about what should stay as it is. "Unmute the speakers but keep the mic muted" came out as unmuting the microphone.
- The request wants a reminder more than once, such as "every hour". A reminder comes once.
- The screen should go dark and the plan keeps it on.

`src/cover/rings.rs` looks at plans with a name, a text or a time of the user in them, because any word may be in those. The model makes a new reminder of anything that has the word in it, so a new reminder is not planned when

- the request ends or changes one that is set, such as "scrap the label reminder",
- it names no time at all,
- it has a condition in front, such as "if it rains remind me to close the window in 10 minutes".

A plan is a guess when

- the request says tomorrow in a word with a slip, and the reminder comes today,
- a clock was read as minutes, or "the train is at 6, remind me 20 minutes before" came to another time,
- a word beside the time is not in the text of the reminder. "Remind me the dentist to call" had the text "call",
- every reminder would go for "get rid of the alarm for work",
- an app or a search got a word of the desktop or of the order for its name, as in "sound off but leave the screen".

The last check and the one for the time also look at plans from a list or a timer that needed no model. "Delete the old checkpoints from downloads" gets a sentence about files and not the list of packages. "The download is complete then shut down" is taken for the condition it is, by the cards too.

The word lists in `src/cover/asked.rs` need an entry for a new command or setting. Without one a right plan can get a needless warning. On 212 plain requests that its author wrote before seeing a result, the check put a warning on about 1 in 12 plans of the model, most of them needless. `tests/everyday/tuning.tsv` has those requests and the ones that were meant to go wrong. Only the author of the rule judged them, and the rows marked `unread` nobody has judged.

A plan from the cards gets a warning too, when the card did not take in all that was asked:

- A step of a list cannot be done, as in "open Discord and Steam" without Discord.
- The request has a time at the end of which something should stop, such as "mute the sound for ten minutes". Makase turns it off and does not turn it on again. Do not disturb has a timer of its own since 0.8.0, and "for an hour" gets no warning there.
- The request has a size or a number the card cannot use, as in "make this half the width" or "night light at 4000".
- It asks why something is so, names one screen where the change is for all, or has a condition or an exception that Makase cannot do.
- It names one place where the change is for everything, as in "bigger text in the terminal". Makase has one text size for all of it.
- It only tells what somebody did or might do, such as "I just muted the mic".
- No phrase fits, and the cards tried twice more. They look for one clear order beside parts that only tell something, and for a phrase with the same words in another order. If Makase has a sentence that says why it cannot do the request, such a guess gives way to it. Any other guess of a card gives way only to some of these sentences: that it is inside another app, that the sound is of one app, that Makase cannot pick what plays, that it cannot wait for something or repeat it, and that it cannot leave one out. So "close the tabs I haven't looked at" closes no window, and "mute the sound as soon as the lecture starts" mutes nothing now.

What else a card leaves out is meant to be a reason. "Set the time zone to Lisbon" is an exception without a warning. It opens the list of zones, and Lisbon has to be picked there.

An order that is taken back in the same line, such as "mute the sound, nah" or "open Firefox, never mind", gets no plan. The same goes for one that is forbidden, as in "do not ever go into full screen", and for one that somebody only tells about, as in "I was about to mute the sound". Of two orders with "or" between them the box shows one, with a warning.

`src/cover/cannot.rs` has one sentence for each kind of thing Makase cannot do. It also knows a look for one screen or one workspace, another day, a picture or a document to edit, a command to run, and a request that asks for nothing, such as "no need to lock it". The clearest of these stop a plan even when the model is sure of it. Three more are about what only the user can pick or find. "Close every window I haven't used since yesterday" closes none, "find files with contract in the name" is no search of the web, and "free up some space" goes to no empty workspace.

A time in front can be a reason. "Zoom call in 5 minutes, open Zoom" opens it now, and "in 10 minutes mute the sound" gets the sentence that Makase cannot do that later. Of a list with one part that nothing reads, such as "open the browser and preheat the oven", the sentence names that part. A question back from an unsure model, such as "Which app?", is only shown when the request has a word for it.

`src/cover/stays.rs` knows a request that only wants something to stay as it is, such as "leave the bluetooth on" or "not now the updates". It gets a sentence and no plan. One part with an order of its own, and the cards get the request. `src/cover/plainly.rs` puts a few requests into the words of a card, such as "copy my ip" and "more yellow".

Makase cannot restart one app. It can close it and then open it again.

`src/guard.rs` goes further for plans that end or delete something. Without words for it in the request they are not planned at all.

`src/guard/meant.rs` has the kinds of sentences whose words fit a plan they do not ask for. These get a sentence and no plan:

- Changing or removing one reminder in words that [the cards](#timers) do not read. The model makes a new reminder of them.
- Muting other people in a call, and deleting files.
- A "do not" with a word behind it, as in "do not ever lock the screen".
- What only names or tells something, as in "we were so close" and "the movie is called play".
- An order that waits for something to be done, as in "the download is finished, then shut down".
- Two sides for one thing, as in "the bar on the left and right".

Some more are put into plainer words before the cards read them. "It's too bright and too quiet" is two orders. "Wifi off and the night light too" turns both off. "Sound off but leave the screen" only mutes. "Mute it no pause it" only pauses.

Three plans say what they leave out. "Cancel the timer" clears every reminder, "skip the intro" jumps ahead by 30 seconds, and "in a new window" is up to the browser. A reminder for a request with no time in it asks for the minutes.

`src/guard/web.rs` looks at every search. It is a clear order when the request names the web or a site, says "search" or "look up", or asks for "a" thing, as in "find me a banana bread recipe". Any other search gets a warning. "Find out when the next full moon is" is one, because nobody named the web. What is the user's own gets a sentence and no search, such as "find out who keeps mailing me", "find the file worksheet_past_tense". What can be a file, as in "find the letter from the bank", opens the file manager instead.

`src/guard/aside.rs` looks at the words beside an order. A reason is no second order, so "normal colors again, i need to check photos" opens nothing. "Shut down for 20 minutes" and "the password of my neighbour's wifi" get a sentence.

`src/guard/left.rs` names more that the plan of a card leaves out. "Play the radio" only goes on with what is loaded, and the plan says so. "Put the music on that I played last Friday" gets a sentence and no plan. "Remind me at 6 and again at 7" reminds once. In "calendar and mail side by side" the calendar is a panel, and a panel takes no side. "Volume 30 on the headphones and 50 on the speakers" sets one volume twice, so it gets a warning as well. So does "take a screenshot without the bar", because nothing brings the bar back.

"The screen is all orange, put it back to normal" turns the night light off. "Black and white, make it normal" came out as leaving full screen, and now it gets no plan.

An order can also be taken back with the reason behind it, as in "restart, no forget it, I haven't saved".

### Questions

`src/state.rs` tells a question from an order by how it starts, and reads which setting it is about from its words. If they do not say, the model reads the question as if it were an order, and the setting its reply would change is the topic. The answer is read from the desktop at that moment, never from the model. When Omarchy does not say, Makase says it could not read it. A command that asks a service, such as the one for the volume, gets 10 seconds. A question that needs two of them can take 20. One that hangs would otherwise hold up every later request of the session. Hyprland's own values and the list of keys have no such limit. A question never changes anything, and one with more than ten words is not matched to a setting. What is only said around a question does not count, such as "at the moment" or the remark in "I'm about to join a call, is my mic muted".

A question needs no verb. "Battery percentage" and "mic status" ask as well, as long as every word is for the thing or for how it is. It can also be about what is open, which workspace this is, how many screens there are, whether the screen is being recorded, where screenshots go, how much of the disk is free, how much memory is in use and what the IP address is. "Why is this thing so slow" opens the activity monitor, "how long is left on my timer" the reminders and "what day is the 15th" the calendar. A question about the age, the parts or the running time of this computer opens Omarchy's About page, and one about updates opens Omarchy's update entry. "Half of what it is now" reads the volume or the brightness first. The address is the one a way out of this network would start from, read with `ip route get`, which sends nothing. Open windows are told by app, title and workspace, as the title is what tells two windows of one app apart. A title may be private, so it is only shown and never kept.

Words of a topic also turn up by chance. "What's 17 times 23" and "what time is it in Tokyo" were told the time here until 0.6.1. Now the time is only the answer when every word of the question is in a list, such as "what's today's date" or "what time is it on my laptop". A word nobody thought of gets a needless refusal. When a question is not about this desktop, the first row offers a web search for it, and nothing is sent until it is picked. Since 0.8.0 a card answers a sum and the time in another place. "How many notifications do I have" gets "Makase cannot answer that."

For the other topics, `TELLS` in `src/state.rs` has the words that the answer covers. When the question has one more, such as "how old is the battery", the answer starts with "Makase cannot tell all of that". When that word names another thing, as in "is my headset connected", there is no answer. A question about the Wi-Fi password in words that no card reads gets the words that do.

26 cards ask about more than settings. They tell the weather, the disk, the memory, the graphics chip, the processor and its heat, how long the computer has been on, its name, its maker and model, the kernel, the address, the Wi-Fi network and its password. Others tell the sound output, the microphone, the Bluetooth devices, the screens, whether updates are ready, the last notification, the time in a city, the time zone, days and sums. `src/facts.rs` has the answers.

- A fact about this computer does not answer a question about something else. "Is my car charged" gets "Makase cannot tell that."
- Updates are looked for by `omarchy-update-available`, which asks the servers of Arch and Omarchy. So that question waits for Enter as well.
- Several questions in one, such as "what time is it and is the wifi on", get one answer after the other. If one of them has no answer, the request goes on as a whole.
- `src/asks.rs` puts a question in English order first, so "how late it is in Moscow" reads as "how late is it in Moscow".
- A question for the password of a person or a site gets a refusal, not the Wi-Fi password.
- `src/days.rs` counts days and hours, and `src/units.rs` reads units.
- The weather, the password and the last notification wait for Enter, and the box says so first. The weather comes from wttr.in through Omarchy's own command. If Omarchy's settings have no place, that command first asks geo.omarchy.org where the computer is.
- The password and the notification go with the next key or when the box closes. A test runs a session and then looks for both in every file it left.
- With a VPN on, the answer for the address has both addresses.
- `src/sums.rs` works with fractions and not with floating point. It says "about" before a decimal that does not end.
- "What did the last notification say" gets the text in the box. "Show my notifications" still puts the last few back on screen, as in 0.7.0.

Since 0.8.0 the computer also answers questions about days, sums and units without the network. `src/days.rs` counts on the calendar: a date, the weekday of a day, how far away it is, the days between two dates or in a month, and when something ends that starts at 7:15 and takes 12 hours. `src/sums.rs` works out sums and `src/units.rs` turns one unit into another. Money of two countries is no unit, because the rate is not on this computer, and Makase says so.

`src/asks.rs` puts a question that no card reads into words that one has. "I got 3 boxes at 6.95 each, what does that come to" becomes "what is 3 * 6.95", and "the battery, is it full?" becomes "is the battery full". A story with numbers has to be understood to its end. "I have 500 and spend half, what is left" is not, so it gets no answer. The new words go to the cards and the topics, and only an answer of theirs counts.

"How do I" is answered with the key when there is one, from `omarchy menu keybindings --print`. People and Omarchy often use other words for a thing, such as "copy" and "Universal copy". `src/state/ways.rs` has a table that joins them. An entry only fits when it has every word of the question, so "restart the wifi" is not answered with the system menu. After the table come the cards, which know a key for some of what they do, and then the names of the keys. Shutting down, restarting and logging out name the system menu instead of a plan, as long as the table has the words. Without a key it shows the plan, unless that plan is a guess. Then Makase says that it cannot tell how.

### Where to look

For a question, and when Makase refuses or is not sure, `src/find.rs` searches three things on the machine: the Omarchy menu as this release has it, the keybindings, and an index of the Omarchy manual. The index is `src/data/manual.tsv`, 180 KB of headings and words that `tools/manual-index.py` takes from the manual of 4.6.2. The words are searched and never shown. The search weighs rare words more, wants most of the request's words in a row and one of them in its title, and shows three rows at most.

A row for a menu opens that menu. A row for the manual opens its page. `makase open` takes only a menu that is there and a page that is in the index. What happens with a key or an entry of a menu is in the next section.

In the sealed test of 0.5.0, 16 of the 40 lists had a row that helped.

The pages of the manual are indexed once and shared.

### Rows while typing

With each request the box asks for three rows, and the session sends them before the plan. When the model starts at once, they come right before its plan, or after 120 ms, because drawing them takes the processor from the model. `src/alike.rs` finds the cards that share words with the request. It knows each card by its title, its phrases and the lines in `src/data/like.tsv`, which are everyday ways to say it. A word that few cards have counts more. `src/rows.rs` adds the keys and menu entries of this desktop and the pages of the manual. Finding them takes about 1 ms.

- A row never decides anything and never takes a request away from a card or the model. Enter without Down is about the plan.
- The plan on screen is not among the rows. A card that goes the other way than the request is left out.
- Rows of older words are gray and cannot be picked, and neither can a row that came less than 400 ms ago.
- A picked card is planned again from how the desktop is at that moment. If undo can reverse it or nothing is lost, it happens at once. Any other shows its plan.

`src/desk.rs` reads the keys and the menu of this desktop with the commands behind them. `src/data/sorts.tsv` has a list of 732 that Omarchy ships, and what each one costs. An entry counts as known only when its name and its command are both as shipped. Its plan takes one Enter once it was on screen for 400 ms, or two if it costs something. Any other is the user's own. The row says so, the plan shows the whole command, and it takes two. At most one row is of that kind. Before it runs, Makase reads the entry again and runs nothing if the command is another one by then. Hyprland runs a key and Omarchy a menu entry, as they do without Makase. On Omarchy 4.5 keys come without their commands, so those rows only show the keys.

### The list of failed requests

`src/misses.rs` keeps it, and only when the file `misses.on` is in the state folder. Only `makase misses on` and `/misses on` make that file. A line has the day, the version, the request, why it is there and which cards came near. Why is one of five.

- `refused`. Makase said it cannot do it.
- `unsure`. The plan had a warning and nobody took it.
- `not_taken`. The plan was on screen for 400 ms, nobody took it, and the next request was about something else.
- `other_row`. Another row was picked.
- `undone`. The change was undone within a minute.

A request is left out when it may hold something private: a reminder, a search, an address, a path, a time with words around it, text in quotes, or a word such as "password", "pin" or "token". That is told by single words with one wrong letter allowed. So it leaves out more than it has to, and it cannot know every way to say something private.

The list is `misses.jsonl`, with mode 0600. It holds 200 requests, and none older than 30 days. Old ones go when the next one comes and with every `makase misses` command. So on a computer where neither happens, an old line stays in the file. Nothing sends the list anywhere. `makase setup --remove` deletes it.

### Going on from the last change

While the box shows what came of a change, the next request may go on from it. After a timer, "make it 2 hours" and "cancel it" are about that timer. After a change of the bar or the dock, "hide it" is about that and not about the window. The box sends the id of that plan along, and the session keeps the last 16 plans it made. `src/follow.rs` knows "a bit more", "less", "the other way", "no, left", "make it 12" and "turn it off". Anything else is read as a request of its own. A follow-up that turns something on or off has to be on screen for 400 ms, because "it" may not be what the user thinks of. "Put it back how it was" is answered with "To reverse the last change, type undo."

- After a change of the cursor, "more", "a bit less" and "make it 32" go on with its size.
- After the sound output, "the other one" is the output that is left. With several left, the box asks which. "No, the bath speaker" takes one by name.
- After an alarm or a reminder, "make it 8", "half an hour later" and "cancel it" change that one. An alarm is found by its time, and a reminder is the one that was set last. "8" alone is the 8 o'clock nearest to the old time. Such a plan says which one it is about, and has to be read.
- After a size or a rate of the screen, "more" and "a bit less" take the next one of the screen, and "make it 1440p" that one. After a turn, "the other way" turns it the opposite way.
- "The other way" after a change that has none gets a sentence, and no plan for the window. "Cancel it" says to type undo, and "keep it" says that it stays.
- "It" after a change of the bar or the dock is never the window in the same box. When no card fits, the box says that Makase cannot do that with the bar.

A box that is opened again goes on from the last change too, for 5 minutes. The journal keeps the actions of a change for that, under `did`. An app, an address and a window leave nothing there, and neither does a list. A reminder leaves its time and not its text. A change that was undone is none to go on from, nor is the one before it. Such a plan has to be on screen before Enter applies it, and "hide it" is about the window again. A session that was started again after a pause reads the plan that the box names from there as well.

When a change of the screen still waits to be kept, the box that is opened again says so and takes "keep it". It asks each new session with `{"op":"waits","seq":0}`, and gets an event only when something waits.

"That's not what I wanted" names the last change and says to type undo. "My computer is slow", "there is no sound", and words about a printer, the firewall or a phone get rows with the places to look. `src/talkback.rs` has all of these. They change nothing by themselves.

### The answer to a question

After a question such as "Which way?" the next request may be the answer, for one request and 60 seconds. "Which one?" takes a word of one of its rows, such as "left" or "the bath speaker", and "the second one". "In how many minutes?" comes from the model, for a reminder without a time, and takes a length or a time of day. The other questions of the model take no answer yet. The box selects its words, so the answer takes their place. An answer typed behind them works too, as in "shut down later 10 minutes".

After a change that named no timer that is set, or too many, a name is an answer as well: "green tea", "the 30 minute one". "The shutdown" is always the one that is set, and never an order to turn the computer off. Alone it tells when that is. Right after something about a timer, "shutdown" and "shut down" mean it too, and get the same change as that timer. To turn the computer off then, say "shut down the computer". When the model takes other words for that order right after something about a timer, the box refuses it and says so. "No, the 30 minute one" right after a change makes the same change to that timer.

- The day in the question counts for the answer. "Shut down tomorrow" and then "11pm" is tomorrow at 11pm.
- An answer out of range keeps the question open, so "30 hours" can be followed by "20 hours".
- "In 2 hours" is taken for "At what time?", and "until 5" for "For how long?". Words about waking answer only the question about waking.
- The model asks such things in its own words. "Set the volume" and then "40" is read as "set the volume to 40".
- "Never mind" drops the question, and the box says "Nothing was changed."
- After the time in a city, "and in Tokyo" is the time there.
- The question is newer than the last change, so it has the first claim on a word such as "left". When another change was made since, it is over.
- The plan is at most `Likely`, so it has to be on screen before Enter applies it.

Anything else is a request of its own. The session cannot tell whether Enter was pressed on a question that came while typing. So "rotate the screen", deleted without Enter, still makes "left" an answer for a minute.

### Switches

Omarchy turns nine things on and off with one command that goes the other way each time: both mutes, the night light, do not disturb, the screensaver, suspend, the bar, the gaps and the square window. `src/switch.rs` reads which way the request wants it and how it is now. The plan keeps the wish, and `apply` looks once more before it runs the switch. When it cannot tell how it is now, the plan says it may go either way and takes a second Enter.

Undo of such a switch looks too, since 0.7.0. If the user has set it back by hand, undo leaves it that way. A Makase from before 0.7.0 reads the same journal and flips the switch as it always did.

Since 0.8.0 the same goes for values: the theme, the bar, the dock, the text size, the font, the background, the sound output, the microphone, the cursor, an exact volume and the window gaps. After a change the journal notes what the value became. If somebody has set it to something else since, undo leaves it alone, says so, and the next undo is for the change before it. For the gaps Hyprland is asked, because a line in the file, a key or the theme may have set them. In a change with more parts, only the part that was set since stays. The journal has the volume and the gaps in a record of their own, and older releases skip it. Undo of a volume step goes back by what the step moved, which is less than a whole step at the top of the range.

### Slash commands

A request that starts with a slash never reaches the model either. `src/slash.rs` answers it from the kept lists, and `makase ask` does so before it looks for a model, so the commands work while the model is still downloading. Tom Ballard wrote them.

| Command | What comes back |
|---|---|
| `/help`, `/?` or a bare `/` | The commands, one per line |
| `/themes` | The theme in use and the installed ones |
| `/theme <name>` | A plan that switches to that theme |
| `/fonts` | The installed fonts |
| `/font <name>` | A plan that switches to that font |
| `/settings` | The names of the settings Makase can change |
| `/misses` | The last requests in [the list of failed requests](#the-list-of-failed-requests), and whether it is on. `/misses on`, `/misses off` and `/misses clear` say what they would do, and Enter does it |
| `/undo` | The last change is reversed |

- A listing is a `question` event, the same event that asks for a missing detail. It is words to read and nothing to apply. The text box holds one that arrives while you type until Enter, as it does every question.
- `/theme` and `/font` come out as the action `theme set` or `font set` and go through the planner and the policy. A theme is matched by its name in any case, by its folder name such as `tokyo-night`, or with one of the typing slips above. A font has to be spelled out. A name that is not installed plans nothing and says so.
- `/undo` changes the desktop, so it is not a session's to answer. `makase ask` and the text box treat it as they treat "undo that", and a session refuses it the same way.
- Anything else after a slash gets a line that points at `/help`. `MAKASE_FAST=off` does not turn the commands off, because no test of the model sends one.

### Lists kept between requests

The three lists cost three runs of the `omarchy` script, and on the test laptop that was the larger part of the wait for a plan. `src/lists.rs` keeps the answers in `~/.local/state/makase/lists.json`, next to a mark of the files they are made from.

- The command list is read out of the `omarchy-*` scripts in the folder `omarchy` runs from. The mark holds the name, size and modification time of each.
- The theme list is the folders under `~/.config/omarchy/themes` and Omarchy's own `themes`. The mark holds their names.
- The font list comes from fontconfig. The mark holds the modification time of every folder under the user's and the system's font folders, which changes when a font arrives or leaves.

A request works the mark out again, which is a few hundred `stat` calls and no process. If it fits the kept one, the kept lists are used. If not, Makase asks Omarchy and keeps the new answer. A list that came back empty is used for that request and not kept, because a failed command should not be what later requests read. The background service asks Omarchy at every login whatever the mark says, so a change the mark cannot see lasts one session at most.

`makase apply` checks the plan against the kept command list too, but only while the scripts that list was read from are unchanged. When one has changed, it runs `omarchy commands --all --json` itself and checks against the answer. So the installed Omarchy still has the last word on what Makase may run.

### The first request

Three things used to make the first request after login slower than the rest: the model file had to come off the disk, the fixed part of the prompt had no saved state, and before 0.3.1 the lists were asked for anyway. So the background service asks Omarchy for the lists once setup is through, and runs the model once with an empty reply. That run reads the whole model into memory and writes the prompt state.

Memory the system needs for something else is taken back, and a model that was read at login may be gone from it hours later. So the text box starts `makase session` as it opens. The session brings the lists up to date if their mark has changed, loads the model and reads the prompt state. The request is typed in the meantime. The boxes of 0.3.1 and 0.3.2 ran `makase warm` for this, and the command is still there for them.

The model starts before the keybindings of this desktop are there, and the rows follow when the plan is made.

### One reader at a time

The fixed part of the prompt holds the names of all themes and fonts. With 150 fonts and 60 themes and nothing read yet, the first plan took 2.4 to 3.6 seconds on GitHub's servers, and 3.9 to 6.4 in 0.5.1. The login service does that ahead of time, and a box opened meanwhile needs the same. In 0.5.1 two processes that read the names at once took up to four times as long as one. So `src/turn.rs` lets one read at a time:

- Whoever reads holds the lock on `reading.lock` in the state directory. The kernel drops the lock when the process ends, however it ends.
- A request does not wait for the service to finish. The service may have started on one thread, because the machine was busy. The request takes a shared lock on `wanted.lock`. The service looks at that lock while the model runs, stops within a step, saves the batches of 256 tokens it has done and lets go. The request loads those and reads the rest. When it is through, or when the box was closed before that, the service looks whether anything is left and reads it.
- A service that finds a request reading waits for it without using the CPU, and then looks in the same way.
- A second request waits for the first one and then finds everything read. After 10 seconds it gives up and reads by itself. The first one may be a `makase ask` that was suspended in a terminal.
- On a disk without file locks each one reads by itself, as in 0.5.1.

The state that comes out is the same to the last byte, whoever read which part of it.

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

That is wire version 1, the JSON form every model through 0.3.2 writes. A model built for wire version 2 says the same things in a compact form: a letter for the kind of action, then the same words with no quotes, brackets or field names.

```
C bar position bottom
Bw SUPER+SHIFT+E|https://app.hey.com|Email
Bk CTRL+A|HOME
Bd SUPER+Q|close-window
Br SUPER+N|C toggle nightlight
U SUPER+F
S input.sensitivity up 50%
A slack
Q1
H1
```

`C` is a command, and `M install.editor.zed` opens a menu entry. `B` is a keybinding, with a second letter for what it does: `w` a web app, `l` a program, `t` a terminal program, `o` an Omarchy launcher, `m` a menu, `p` a panel, `k` a key press, `d` a window action, `r` a command. `U` removes a binding, `S` changes a setting and `A` starts a program at login. A label is written only when it is not the one the binary would make itself, and a site Makase knows is written as its short name, so `Bw SUPER+Y|youtube` is the whole YouTube binding. A question or a reason is its place in the table in `src/talk.rs`, because the model picks one of a fixed few and never words its own.

The compact form exists because the reply is where the time goes. Each token of a reply is one pass through the model, and the JSON form spends most of its tokens on quotes, brackets and field names.

The binary reads `makase.wire_version` from the model file's metadata and takes a file without it as version 1. It builds the grammar and reads the reply in the form that model writes, so a model from an earlier release keeps answering during an update. `tests/fixtures/wire_v2.json` pins the compact form for `src/wire.rs` and `train/wire.py`. Commands, menu entries, settings and window actions go by name, and the test fails if a name a trained model may write is renamed or removed. Questions and reasons go by number, so the test also holds those two tables to their order.

A compact line has no closing mark, and the start of one is often a whole line too: `S general.gaps_in 1` is what is left of a 10 when the reply runs into the token limit. So the shim reports whether the model ended the reply itself, and a compact reply that was cut off is refused. A cut-off JSON line lacks its closing bracket and never parsed.

A command is a list of words for `omarchy`. A keybinding names its keys and one typed target: something to open, a key to press, a window action from a fixed list, or an allowlisted command. `set` changes one setting from the table in `src/settings.rs`. `start` launches a program at login. A question means the request left out a detail. A handoff means the request is real but outside what Makase does.

For a keybinding that opens a program, the binary looks for the program's `.desktop` file in the usual application folders. An entry with `Terminal=true` makes it a terminal binding and any other entry makes it a window binding, whatever the model picked. With no entry the model's pick stands.

A request can hold up to three changes, and the reply then has one line per change. A question or a handoff is always the whole reply. If a later step fails, `apply` undoes the earlier ones. [Steps about different parts](#when-a-change-is-done) of the desktop run at the same time. Settings that follow each other are written together: each file once, one reload and one look at its errors for all of them. If Hyprland refuses one, all of them come out again. A setting that builds on an earlier one in the plan, keyboard options, the layout and gestures still go one at a time. So does every setting when Hyprland already reports an error, because errors are compared by their words.

`apply` builds the plan again from the saved actions, against the desktop as it is at that moment. If the result reads differently from what the user saw, because a key got bound, a file moved or a setting changed in between, nothing is applied. `apply` saves the new plan under the same id and prints it as a `proposal` with `"changed":true`, and the box shows it and waits for another Enter.

Omarchy's volume command only moves the volume by an amount. For an exact level Makase reads where the volume is and makes one move. When it cannot read that, it goes down by 100 and up from there. It does the same on Omarchy 4.5 when the right side is louder than the left, because 4.5 starts from the left one and newer versions start from the louder one. The undo history holds the way over 0, which an older Makase can read too, and `undo` makes it one move from wherever the volume is by then.

"undo", "undo that", "revert" and a few more phrasings typed into the box reverse the last change without going through the model.

### Names are copied, not spelled

A small model garbles names it has never seen. An early version turned `pavucontrol` into `pavu` and `ubuntuforums.org` into `ubentufim.org`. So for a keybinding, an autostart entry or a dock pin, the grammar lists the words of the request, and the app name has to be one of them. A web address typed in the request has to come back as typed, and a key can open one that the model was not offered. A background is any run of one to three words of the request, and the binary then looks for a file by that path or name in the theme's backgrounds, `~/Pictures` and `~/Downloads`. The model still decides which word is the app. It no longer spells it.

Seven commands are exempt because nobody types them: `code`, `nvim`, `hx`, `ghb`, `xournalpp`, `element-desktop` and `telegram-desktop`. A site named without its address, such as "youtube", still comes from the model's memory.

The model sometimes answers "bind super+k to kagi" with a program called `kagi`. Kagi is a website, and no training row starts a program of that name. So when a binding names one of the 162 web apps Makase knows as if it were a program, and the machine has no desktop entry for a program of that name, `bind::settle_webapp` makes it the web app. Three names are left alone because people install them as programs: `dropbox`, `onedrive` and `coda`. `claude` and `gemini` are websites and command-line tools both, so a request with a word for a terminal keeps the terminal program.

The cost is that a typo in an app name stays a typo. "bind super+f to frecad" binds `frecad`, and the plan on screen shows it before anything is written.

### A desktop app or a terminal program

Nobody can tell from a name alone whether a program opens a window or needs a terminal. The training data settles it by rule: a program is a desktop app unless the request has a word for a terminal in it, or the program is one of the 128 terminal programs the data was built with, such as `btop`, `lazygit` and `nvim`. The model learned that rule and still guessed on names it had never seen. Seven of nine fine-tunes of the 0.4 model called `sntop` a terminal program.

So the binary applies the rule itself, in `Hints::tidy`, after the reply is read. A terminal binding for a program outside that list, from a request with no word such as "terminal", "tui", "cli", "shell" or "console", becomes a desktop app binding. "bind super+g to sntop in a terminal" stays a terminal binding. The list is `TUIS` in `src/hints.rs`, and `tests/fixtures/hints.json` pins it to `train/spec.py`.

The grammar could not do this. With the terminal kind held back, the model's next choice was a window action and not a desktop app, so `sntop` came back as "make the window shorter". On the user's machine a desktop entry still overrides the rule both ways.

### Omarchy A

[Omarchy A](https://github.com/OrchardLinux/omarchy-a) is Omarchy for Apple tablets and phones. Its desktop is labwc and not Hyprland, and its `omarchy` is a short script of its own. Tom Ballard, who contributes to the port, wrote Makase's support for it. Two things differ there, and neither happens on any other Omarchy.

**The command list.** Makase runs a command only if the installed Omarchy lists it. Omarchy A's `omarchy` cannot list its commands. It answers `omarchy commands --all --json` with `Unsupported Omarchy CLI command in this labwc port` and exit code 2. On that exact answer, and no other, `src/catalog.rs` builds the list itself. Every program named `omarchy-<words>` in `$OMARCHY_PATH/bin` or `/usr/bin` becomes the command `omarchy <words>`, which is how Omarchy names its scripts. Omarchy's scripts say in their first lines whether they are hidden or need sudo, as `# omarchy:hidden=true` and `# omarchy:requires-sudo=true`, and those lines are kept to. A script with no such line counts as an ordinary command.

This list is a guess. A program on disk is not proof that `omarchy` routes to it, and the port's `omarchy` routes to few. A command it does not route fails when Makase runs it, with the port's own message, and nothing is changed. The allowlist in `src/policy.rs` applies as it does everywhere, so the guess cannot add a command Makase would not run on Omarchy itself. `makase doctor` says when the list was read this way, and does not fault the port for the commands it lacks.

**Theme colors.** A labwc desktop has no Hyprland border colors. The port has a command that changes one color of the theme in use, `omarchy theme color-set <name> <#rrggbb>`, and `omarchy theme color-set reset` to copy the theme's own colors back. Where the command list has it, Makase offers these:

| Request | What comes back |
|---|---|
| `/colors` | The accent, background, text, selection and muted colors of the theme in use |
| `/color <name> <color>` | A plan that sets one, from a color name or `#rrggbb` |
| `/reset` or `/color reset` | A plan that puts the theme's own colors back |
| "make the background #0d1117", "change the accent color to purple", "reset theme colors" | The same plans, read by `settings::parse_theme_color_request` with no model |

- The five colors are settings named `theme.color.accent` and so on, in a table of their own in `src/settings.rs`. They are not in the table the model's grammar is built from, so the model cannot write one and the training rows do not change.
- The planner refuses a theme color on an Omarchy without the command. Omarchy 4.5.0 has `omarchy theme color`, which prints a color and sets none, so nothing here shows on it. A unit test holds the 4.5.0 command list to that.
- The old value is read from `colors.toml` before a change, and undo sets it back. A reset copies the whole file, so its undo sets back every color that differed from the theme's own.
- If the model answers "make the border purple" with the Hyprland border setting, the planner turns it into the accent color on a desktop with no Hyprland config and the color command.
- Plain words are matched by keyword before the model reads them. "Reset" needs a word such as "color" beside it, because a reset is of every color.

What this needs from the port, as of 2026-12-11: the released Omarchy A routes `version`, `update`, `migrate` and `hook install` and nothing else, so Makase can change nothing on it yet. The theme and font routes and the `color-set` command are in a change Tom has proposed to the port, [omarchy-a #412](https://github.com/OrchardLinux/omarchy-a/pull/412), which is in review. If the command is renamed before it lands, the theme colors stay off until Makase follows.

`tools/omarchy-a-rehearsal.sh` runs the binary against stand-ins copied from the port's scripts: the list, the color commands, apply, undo, a reset and its undo. It then swaps in an Omarchy that lists its commands and checks that none of it shows. CI runs it on both processor types.

## What it can change

With a window, always the one in use or one of an app that was named: close it, end its program by force, full screen and back, fill the screen, minimize and bring back, float or tile, keep on top, center, bigger, smaller, swap with a neighbor, move to a workspace or to the other screen, see-through or solid.

Go to a workspace by number, to the next, the previous, the last one used or an empty one, and to the other screen.

Open and close: an installed app, the terminal, browser, file manager, editor or music app, a private window, a site by name or address, a folder by name, the last screenshot, the last download, a web search or a YouTube search. Go to an app that runs, or close it.

The music player: play, pause, next, previous, skip by seconds, and what is playing.

Outside of Omarchy's commands: Wi-Fi on and off, disconnecting a VPN of the network settings, the screen off until a key is pressed, a charge limit for the battery where the kernel offers one, and dictation. Since 0.8.0 also the size, the rate and the turn of the screen in use, the size of the cursor, the sound output and the microphone by name, do not disturb for a while, a shutdown later, a reminder to wake up, airplane mode and the trash.

Questions, which change nothing: how the desktop is set, which key does something, what is open, and [the ten cards](#questions) for the weather, the disk, the memory, the graphics chip, the address, the Wi-Fi network and its password, the time in a city, the last notification and sums.

Through `omarchy` commands: themes and fonts from the lists your machine reports, installing a theme from a repository address and removing one. A background by file or name, or the next one. Bar position and background. Dock position, auto-hide and pinned apps. Window corners, transparency, gaps on or off and the default layout. Display scaling, by step or exact. The laptop's own screen on, off or mirrored. Text size. Night light, screen and keyboard brightness, volume, microphone mute, audio output, Bluetooth, touchpad, touchscreen. Power profiles. Wi-Fi band and DNS. Stay-awake and do not disturb. Clearing the notifications, dismissing the last one and showing the last few again. Reminders. Screenshots. Default browser, terminal and editor. Lock, log out, restart and shut down. Restarting Wi-Fi, Bluetooth, audio or the shell.

Through settings, each with an exact value, a relative change or a reset: pointer speed and acceleration, scrolling, touchpad taps and gestures, key repeat rate and delay, keyboard layouts, Caps Lock and modifier swaps, the compose key, gap sizes, border size and colors, corner radius, opacity, dimming, blur, shadows, snapping, tearing, variable refresh rate, cursor hiding, zoom, idle lock and screensaver times, the bar clock's format and the volume as a percentage.

Through the Omarchy menu: any of its 214 entries, such as installing or removing a listed app, updating the system, screen recording, the color picker, the timezone, the fingerprint reader or a config file opened in the editor. Makase opens the entry and Omarchy's own flow takes over.

Keybindings can open an Omarchy launcher (browser, terminal, editor, file manager, Spotify, Signal, 1Password), any app or terminal program by name, a web app, an Omarchy menu or a shell panel. They can press another key ("ctrl-a goes to the beginning of the line"), run one of 58 window actions such as close, fullscreen, focus left or workspace 3, or run an allowlisted command. A keybinding can also be removed.

The user's own keys and menu entries, once one is picked from [the rows](#rows-while-typing).

`makase policy` prints the commands, settings and menu entries the model may write. `makase cards` prints the cards.

## Setup

`omarchy plugin add` clones the plugin repository and runs nothing from it, so the plugin sets itself up when Omarchy loads it. The manifest declares two kinds. `overlay` is the text box. `service` is `plugin/Service.qml`, which Omarchy loads as soon as the plugin is enabled and again each time the desktop starts. It runs `makase setup --auto`, and it keeps [the window the box opens in](#the-window-it-opens-in).

Setup does three things. Run with `--auto`, it then gets the first request ready, as described above, and looks for a newer release last.

1. Links `~/.local/bin/makase` to `bin/makase` in the plugin folder, the script that starts the binary for this processor. A real file already at that path is left alone. So is a link that points anywhere but into the plugin folder, unless the user runs `makase setup --link`. Removal follows the same rule.
2. Binds `SUPER + CTRL + M` to the text box through the same planner as any other keybinding, so a key that is taken is never replaced. This happens once. `~/.local/state/makase/setup-key` records it, and a key the user later removes stays removed.
3. Downloads the model when the file in the data directory is missing or is not the one this build expects. Two models of the same design are the same size to the byte, so the size alone cannot tell an update from the model before it. Setup writes the model's SHA-256 to `makase.gguf.sha256` once it has checked the file, with the size, the modification and change times and the inode the file had then. Later runs compare that stamp with the hash in the build. A model with no stamp, one that no longer matches its stamp, or one with a stamp from before 0.4.3 is hashed again before anything trusts it. So is one that other users could write to, or whose stamp or folder they could. The folder has to belong to the user and is closed to everyone else, and it may not be a link. The model, the download, the lock and the stamp have to be plain files of the user's. A setup the user runs by hand hashes the file whatever the stamp says. `curl` writes to `makase.gguf.<hash>.part` and resumes a cut-off download. The hash in the name keeps the leftovers of one model from being continued with the bytes of another. `curl` may fetch what is left of the model's size and no more, over HTTPS only, and setup stops a download that grows past the size or runs longer than an hour. A connection has 60 seconds for its first byte and is given up after 15 seconds with nothing new. Setup then opens another and goes on from the bytes on disk. Four tries in a row that bring less than 1 MB together end the download, and a silent one counts as two. A 404, a 403 on the first try, a full disk or a certificate that is not trusted ends it at once. The binary checks the size and the SHA-256, then renames the file into place, so the old model stays whole until the new one is.

The address in `src/setup.rs` names one revision of the Hugging Face repository, so the file behind it cannot change. A release that ships a new model changes the address, the size and the hash, and the next setup run fetches it.

One download runs at a time. Setup takes a lock on `makase.gguf.lock`. A second setup, such as the one the text box starts when a request arrives before the model, reports the first one's progress and returns when it finishes. `curl` is started so that it dies with the setup process that owns it.

`makase ask` prints `{"event":"setup","need":"model"}` instead of a plan when no model Makase shipped is there and the request needs one. Theme and font names and the questions the desktop can answer are answered without it. A file with any other checksum counts as missing and is never loaded. `MAKASE_MODEL` and a system-wide install are the user's own choice and are used as they are. The text box answers by running `makase setup --model-only`, draws the `download` events as a progress bar, and asks again on `ready`.

Setup also brings the state directory of an older release up to date. Releases before 0.3 stored each request in the undo history and left the directory readable by other users. Setup takes the requests out and closes the directory, the history and the waiting plan to everyone but the user.

`makase setup --remove` deletes the tagged binding line, the model, the command link and the state directory. It stops the timers first, see [timers](#timers). `omarchy plugin remove` deletes the plugin folder.

The plugin repository, [omarchy-makase](https://github.com/itsthecsguy/omarchy-makase), is built by `tools/publish-plugin.sh` from `plugin/`, the license and the binary of a release.

### Updates

`omarchy update` does not touch plugins. A Makase update arrives when the user runs `omarchy plugin update`, which fast-forwards the plugin folder to the newest commit of the plugin repository, checks the manifest and reloads the plugins.

That reload reads every manifest again and builds the plugins anew, but the running shell remembers each folder it has loaded QML from until it restarts. A changed file in a folder it knows still comes from memory. A new file in such a folder is refused with "File name case mismatch", which is what a first attempt with hashed file names ran into. So through 0.3.0 the old text box stayed in place after an update until `omarchy restart shell`. `tools/publish-plugin.sh` now publishes the QML in a folder whose name carries a hash of its contents, such as `ui-f97e7f0d/`, and points the manifest into it. Changed QML means a folder the shell has never seen, and the shell reads it from disk during the reload. `plugin/ui/` in this repository keeps the plain name.

Nothing in Omarchy tells the user that a plugin has a newer release, so Makase looks for itself. The background service runs `git ls-remote --tags` against the repository the plugin folder was cloned from. So does a request when the last look is more than a day old, because a desktop that stays up for weeks never starts the service again. The service looks last, after the download of the model and after it got the first request ready, because a connection that hangs holds the look up for 20 seconds. Through 0.5.1 it looked first, and all of that waited. A download that fails does not stop the look. If the highest `vX.Y.Z` tag is above the running version, Makase sends one desktop notification with the update command, and `makase doctor` and `makase updates` repeat it. A look that fails is tried again after an hour. The call asks for a list of tags and sends nothing about the user, the desktop or the requests. `makase updates off` stops it. `~/.local/state/makase/updates.json` holds what it learned.

A release may expect a newer model. The reload after `omarchy plugin update` starts the background service again, and the service starts the download. Until the new file is in place and has passed its checksum, the model that is already there answers requests, as long as it is one an earlier release shipped. `src/setup.rs` lists the sizes and hashes of those. A request also starts the download when nothing else has, in a process that outlives the text box. The box shows a download bar only when there is no usable model at all, which is the first run.

A release goes out in this order, so that no step points at something that is not there yet.

1. Upload the model to Hugging Face. Old revisions stay. Every released build names one revision, and a user who goes back to an older build downloads that model again.
2. Put the new address, size and hash in `src/setup.rs`, and move the old size and hash into the list of earlier models there, so the old model keeps answering while the new one downloads. Tag the release and let the release workflow build the binary.
3. Run `tools/publish-plugin.sh --candidate <version>`. It pushes the release commit to a branch of the plugin repository that no installed copy follows. Point one real machine at that branch, run `omarchy plugin update` there and try the box. Then `tools/publish-plugin.sh --promote <version>` fast-forwards the default branch to that same commit and tags it. The history of the default branch is never rewritten: an update is a fast-forward, and a rewritten history leaves every installed copy unable to update.
4. Open a plugin verification request at the marketplace for the new commit. Until a maintainer approves it, the listing says "Update unverified".

`tools/update-rehearsal.sh` replays an update on a Linux machine with stand-ins for the desktop commands: the previous release's binary and model, then a build that expects another model, then one that expects a third model of the same size. It also checks the release notice against a local repository with a newer tag. `tools/same-model-rehearsal.sh` does the same for two releases that share a model, with their real binaries. No download may start, a change the old one made can be undone by the new one, and the old one still works when it is put back.

## Safety rules

- **Default deny.** A command runs only if a rule in `src/policy.rs` matches it and accepts its arguments. What is not an Omarchy command runs only as a card, and a plan names the card and its values. It holds no command line and no Lua.
- **The installed Omarchy has the last word.** The command must appear in that machine's `omarchy commands --all --json`, and must not be hidden or marked as needing sudo. A subcommand such as `bar position` must appear in the usage text of its command.
- **No shell.** Commands run as argument lists. Flags are refused. The user's own keys and menu entries are the exception. `src/desk.rs` hands a key's command to Hyprland with `hl.dsp.exec_cmd`, which runs it in a shell, as pressing the key does. It can only be a command that is in the user's config at that moment, after they picked its row.
- **Names are only names.** The title of a window, the name of an app and the label of a menu entry can come from anybody. They are shown as plain text, without control letters, and never become part of a command, apart from the file name of an app's desktop entry.
- **The risk tier comes from the rule**, never from the model. Changing a default app, logging out, shutting down and turning off Bluetooth or the touchpad always ask first. For a card the tier comes from what the card costs, and a test holds the two against each other.
- **The request is data.** Makase tokenizes it without special tokens, so typed text cannot open or close a chat turn.
- **Keybindings and settings are rendered by the binary.** There is no raw command target and no raw Lua. A setting is one tagged line in `input.lua` or `looknfeel.lua` with a value the table's range accepts. After writing a line, Makase has Hyprland read its config and asks for the errors, and removes the line if Hyprland reports an error it did not report before. An older error stays the user's to fix, and the box mentions it once the change is made.
- **The reload and the question about errors are one request.** It is the one `hyprctl --batch "reload ; configerrors"` sends. Hyprland 0.57.2 empties its list of config errors at each `hyprctl eval`, and Omarchy's shell sends one after each reload. With two requests the list was empty by the time Makase asked, and in a test on Omarchy 4.6.3 it said "applied" for a refused value 20 of 20 times. An older error can be missing from that list for the same reason. So when an error comes up, Makase puts the old files back and has them read too. If they give the same error, the change goes in again. From then on it reads the config once before each change, until the error is gone.
- **What another program saves is kept.** Makase looks at the file again right before the new one takes its name. If somebody saved it since it was read, Makase starts again from the new text, up to five times. The same goes for `shell.json`. A file saved after the change went in does not get its old text back when the change is taken out. Only the lines of Makase come out of it.
- **One change, one reload.** Hyprland watches its files and reads all of them again when one is replaced. Makase asked for a reload as well, so every change laid out the screen twice. Hyprland hears that a file was replaced when the old one is gone, which is when nobody has it open. Makase keeps the old file open until its own reload is done. By then Hyprland watches the new file. Where this does not work, there are two reloads as before.
- **Hyprland is asked on its own socket.** `hyprctl` only passes the question on, and starting it takes longer than the answer. Without a whole answer in a second Makase starts `hyprctl` after all, and does so for every later question of that run.
- **Undo knows of a change before it is made.** Closing the box or logging out does not stop a change, but the kernel can kill Makase when the machine is out of memory. So the lines go in the journal right before they go in the files. When the change is through, its own entry takes the place of that one. When it is taken out again, the entry goes too.
- **The menu is an allowlist too.** Each of the 214 routes is listed in `src/routes.rs`. 167 of them ask first, including every install, removal, update and reset.
- **A reminder goes out again.** Undo stops the timer of the reminder that was just set, and leaves the others. Makase finds it by the minutes and the time in its name. When it came by now or somebody cancelled it, undo says so and changes nothing. The next sound output goes back to the one before.
- **Undo reads the old value first.** If the old value can't be read or fails the same checks as a new value, the change is recorded as having no automatic undo.
- **A font change shows no "done".** Omarchy's font command starts its shell again, and the box goes with it. The change, its line in the journal and undo are not affected.
- **A window is not waited for.** Omarchy installs a missing app in a terminal, and that command ends when the terminal is closed. Makase stops waiting once its command has moved to a control group for an app, and the box closes. It does not learn how the install ends. Undo asks for the default app again and steps over an install that changed nothing. While the window of such an install is open, undo stops there, because the change before it is older than the one the user thinks of. An install with another one after it in the same request is waited for as before. Pacman lets only one run at a time.
- **A saved plan is not trusted.** `apply` runs every check again, and applies nothing if the plan no longer reads the way the user saw it. An Enter that came before the plan is only good for one that `apply` can find the way back for, or that loses nothing.
- **The request is not kept,** unless the user turns on [the list of failed requests](#the-list-of-failed-requests). It reaches the binary on standard input, in a session as in a one-shot `ask`, and neither the saved plan nor the undo history stores it. They do hold what the plan does, such as the text of a reminder or the words of a web search. The saved prompt state holds the fixed part of the prompt and nothing of a request. The state directory is readable by the user alone.
- **A session only plans.** It cannot apply or undo. Those start from Enter, as processes of their own.
- **Only shipped weights are loaded.** A file in the data directory must match the SHA-256 of a model Makase released. A session checks again when the file changes under it.
- **Setup stays in its lane.** It touches `~/.local/bin/makase` only when that path is empty or holds its own link.

The grammar is there for accuracy. The checks after it are there for safety, and they do not depend on the model behaving.

## The model

`makase-135M-v2-Q4_0.gguf` is SmolLM2-135M with its vocabulary cut from 49,152 tokens to 6,144 and every weight fine-tuned on about 496,000 examples. Nine runs were trained, five of them were averaged into one set of weights, and the average was quantized to 4 bits. It is 64 MB and Apache 2.0. It writes the compact reply form, so a binary older than 0.4 cannot use it.

It is on Hugging Face at [thecsguy/makase-v2-GGUF](https://huggingface.co/thecsguy/makase-v2-GGUF). `hf/stage-v2` holds the card and the license, and `hf/upload.sh` publishes them with the file.

The models of earlier releases are at [thecsguy/makase-GGUF](https://huggingface.co/thecsguy/makase-GGUF): the 105 MB SmolLM2-135M fine-tune of 0.3.1 and 0.3.2, the 153 MB LFM2.5-230M fine-tune of 0.3.0 and the 343 MB Qwen3.5-0.8B fine-tune of 0.1 and 0.2. `hf/stage` holds those files, and `hf/upload.sh v1` publishes them.

Scores are exact matches of the whole reply, through the real binary. The last three columns are the models of 0.3.2, 0.3.0 and 0.2.

| Test | Rows | 64 MB | 105 MB | 153 MB | 343 MB |
|---|---|---|---|---|---|
| Five hand-written tests | 752 | 744 | 739 | 739 | 734 |
| Unseen names | 420 | 420 | 420 | 420 | 413 |
| Held-out generated rows | 600 | 599 | 597 | 597 | 596 |
| Unseen names, second set | 420 | 420 | 420 | 420 | 412 |
| Reminders with unseen tasks | 120 | 120 | 120 | 120 | 106 |
| Held-out generated rows, second set | 1,200 | 1,191 | 1,190 | 1,194 | 1,188 |

The 64 MB column is the 0.4 binary and its model together, and the binary does more of the work than it used to. Three rules written for 0.4 change a reply after the model wrote it, or answer in its place: [the web app rule](#names-are-copied-not-spelled), [the terminal rule](#a-desktop-app-or-a-terminal-program) and [the requests that need no model](#requests-that-need-no-model). Before those rules the same file missed 14 or 15 of the hand-written requests, depending on the build, and 2 of the 840 names. The web app rule fixes five hand-written requests, the theme lookup one and the terminal rule both names. With `MAKASE_FAST=off` the hand tests come to 743.

No test is clean for the 64 MB model. I picked it from six averages after scoring each of them on every row of the table, and I wrote the three rules after reading its misses. The misses of the hand tests had already shaped the training data over several rounds. Its training rows are the ones the 105 MB model got, so the last three tests still hold only requests no model was trained on. For the 105 MB model those three were clean: they were written after the last change to the training data and before that model was trained. The 343 MB model never got the larger training set, so its column shows an older release and not what its design can do.

The unseen-names tests are requests built on Debian package names that no training request contains. They check that the model can copy a name it has never seen. The 343 MB model's misses there were all the choice between a desktop app and a terminal program, which nobody can settle from the name alone. The training data since 0.3.0 settles it by rule: a program is a desktop app unless the request says terminal, and the program's desktop entry overrides that on the user's machine. Since 0.4 the binary holds a reply to the same rule.

On an Intel Core Ultra 5 250K Plus with 6 threads, a reply is 6.7 tokens long on average, where the JSON form of 0.3.2 took 13.0. The model writes it in about 16 ms, where the 105 MB model took about 47 ms. `tools/bench.py` times whole requests there, six different ones, ten times each.

| | 0.4 | 0.3.2 |
|---|---|---|
| Model file | 64 MB | 105 MB |
| One `makase ask`, middle of 60 | 48 ms | 135 ms |
| One request in an open session, middle of 60 | 26 ms | no session |
| First request of a session | 42 ms | no session |
| Peak memory of the process | 88 MB | 228 MB |

The laptop notes below have the times on an i7-1185G7.

### Why this model

0.3.0 shipped the LFM2.5 fine-tune, whose license allows commercial use only below 10 million US dollars of yearly revenue. That is no trouble for a plugin and a real one for shipping inside Omarchy. So 0.3.1 looked for a base under Apache 2.0 that is no larger and no slower, and fine-tuned three on the same rows.

| Base | File | One run, hand tests missed | Reply, per token |
|---|---|---|---|
| SmolLM2-135M | 105 MB | 11 to 18 | 3.6 ms |
| LFM2.5-230M-Base, the model of 0.3.0 | 153 MB | 17 to 22 | 4.6 ms |
| Granite 4.0 350M | 237 MB | 13 | 9.5 ms |

SmolLM2-360M was dropped before its run finished, because its untrained file was both larger and slower than Granite's. Granite is the most accurate of the three after one run. It lost on size and speed. The six-run average of SmolLM2-135M misses 13 hand-written requests, the same as the five-run average of LFM2.5 that 0.3.0 shipped.

Each family marks the turns of a conversation with its own tokens. `src/prompt.rs` and `train/prompt.py` hold two styles and pick one from the model's vocabulary by the same rule: ChatML with an empty `<think>` block for Qwen and LFM2.5, and plain ChatML for SmolLM2, which has no `<think>` token. An earlier model keeps answering during an update, so the binary needs the old style as much as the new one.

`hf/stage/README.md` is the model card of the 105 MB model, with per-test scores, the known misses, the prompt format and how the data was made. `hf/stage-v2/README.md` is the card of the 64 MB model.

### What 0.4 changed

The base and the training rows are the ones of 0.3.1. Three changes took the file from 105 MB to 64 MB and the reply from about 47 ms to about 16 ms.

- **A compact reply form.** [The first request](#the-first-request) shows both forms. With the same seed and learning rate, one run that writes JSON missed 18 of the hand-written requests and one that writes the compact form missed 17 to 19, in replies half as long. A shorter form that numbers the settings, menu entries and window actions saved one more token per reply and missed 22, so 0.4 writes their names.
- **A vocabulary of 6,144 tokens.** `train/cut_vocab.py` keeps the tokens the policy and the training rows use and drops the rest of SmolLM2's 49,152. Each dropped token was a row of the embedding table, in the file and in memory. With the same seed, the full vocabulary got 98.76% of the validation rows right and the cut one 98.74%.
- **4 bits for every weight.** Q4_K_M keeps some weights at 5, 6 and 8 bits, which made a 78 MB file here. Q4_0 made 64 MB. The two files missed the same requests in every test, and the reply took 19 ms from the larger one.

An importance matrix for the quantizer did not help. The file made with one missed 16 hand-written requests where the plain one missed 15.

Nine runs were trained and five went into the average. `train/soup.py --greedy` scores each run on the validation rows, takes them best first and keeps one only when the average with it gets at least as many replies right. Averaging all nine got 98.9% of the validation rows and the five kept got 99.1%. On the tests the two came out close: the average of all nine missed one hand-written request fewer and one of the 840 names more, and the names set has to be clean.

### The 19M student, not shipped

The plan for 0.4 had a third step, a model of 18.8M weights in a file of 12 to 16 MB. `train/prune_student.py` cuts it out of the fine-tuned 135M model and keeps 7 of the 30 layers at a width of 512. `train/cache_logits.py` saves the odds that eight of the fine-tunes give their 32 most likely tokens at every answer token. `train/distill.py` trains the student on those odds and on the answers.

It is fast, and it is not accurate enough to ship. The best of six runs got 98.35% of the validation rows, where the average of its teachers gets 99.1%. Both columns below went through the same 0.4 binary.

| | 135M, 64 MB | 19M at Q6_K, 16 MB | 19M at Q4_K_M, 12 MB |
|---|---|---|---|
| Hand-written requests missed, of 752 | 8 | 23 | 24 |
| App names missed, of 840 | 0 | 7 | 7 |
| Reminders missed, of 120 | 0 | 42 | 46 |
| Held-out rows missed, of 1,200 | 9 | 13 | 13 |
| One `makase ask` | 48 ms | 20 ms | 20 ms |
| One request in a session | 26 ms | 5 ms | 5 ms |
| Peak memory | 88 MB | 34 MB | 30 MB |

The reminders show what goes wrong. The student ends a made-up task after its first word, so "in 10 minutes remind me to glaze cleancss" comes back as a reminder to "glaze". Copying text it has never seen is what a model this small does worst, and the reminder and name tests exist to catch that.

Three epochs, the setting the plan gave, got 95.0% at learning rate 1e-4, 96.8% at 3e-4 and 97.7% at 5e-4. Ten epochs got 98.35% at 5e-4, 97.76% at 1e-3 and 96.83% at 2e-3. An average of six seeds was not tried. Averaging gained the 135M model about 0.2 points on validation, and the student is 0.75 short there and much further on the reminders. The three scripts stay in the tree, and each has a `--self-test`.

## Build

```
cargo test                                 # no model needed
cargo build --release --features llama     # the real binary
```

The `llama` feature needs cmake and a C++ compiler. It expects llama.cpp at `vendor/llama.cpp`, or wherever `MAKASE_LLAMA_SRC` points, and links it statically. The binary is about 10 MB on x86-64 and 9 MB on aarch64, and depends on libc only.

`makase setup` puts the model at `~/.local/share/makase/makase.gguf`. `MAKASE_MODEL` points the binary at another file. `makase doctor` checks the result.

`tools/build-release.sh` is the build every release uses. It fetches llama.cpp at the commit in `llama.commit`, compares [our own code for the sums](#the-sums) with it, and refuses a binary that needs a glibc newer than 2.39. It builds for the machine it runs on, and the release workflow runs it on an x86-64 and an aarch64 runner. `tools/guess-check.py <binary>` then fetches the model and scores the binary on every test set in `train/`, in four parts that CI runs beside each other. A build may miss 15 of the hand-written requests, 1 in each half of the app names, 1 of the reminders and 24 of the requests with a typing slip. Two processor types add the same numbers in a different order, so one request the model is unsure about can come out differently.

| Variable | Meaning |
|---|---|
| `MAKASE_MODEL` | Path to the GGUF file |
| `MAKASE_THREADS` | CPU threads. Without it each request takes the number of physical cores, at most 8, and fewer when other programs are using the CPUs. See below |
| `MAKASE_TIMING` | Print token counts, timings and the peak memory of the process to stderr |
| `MAKASE_GUESS=off` | Read each request whole and write the reply one token at a time. See [Guessing ahead](#guessing-ahead) |
| `MAKASE_KERNEL` | `off` leaves the sums to llama.cpp's own code, and `avx512vnni`, `avxvnni`, `avx2`, `dotprod` or `neon` picks ours by name. A name this processor cannot run counts as `off`. See [The sums](#the-sums) |
| `MAKASE_KV` | `f16` or `q8`: how the context stores past tokens. For measuring the two side by side |
| `MAKASE_FAST=off` | Send every request to the model, including the ones that a card reads or that only name a theme or font |
| `MAKASE_CPU=native` | At build time, compile llama.cpp for this CPU instead of plain AVX2 on x86-64 or plain ARMv8-A on aarch64, and leave our own code for the sums out |
| `MAKASE_REPACK=on` | At build time, let llama.cpp repack 4-bit weights when it loads them. See below |

The model's threads wait for each other by spinning. On a machine where every CPU has work, a waiting thread takes the CPU from the one it waits for. On 14 CPUs with a load of 29, a request at 8 threads took 17 to 29 seconds and one at a single thread took 0.1 s. So `src/threads.rs` counts the threads that want a CPU before each request and takes no more than are left. If a step still takes far too long, the shim stops it, does it again on one thread and stays there for the rest of the reply. Four requests that start in the same instant need that, because each of them finds the machine idle.

A slow machine goes over that limit too, with nothing else running. Through 0.5.1 the shim took it for a crowded one, threw the step away and went on with one thread, which made the slowest machines about twice as slow as they are. So a step over its limit is stopped only if other programs took CPU time from it. A thread that waits spins, so on a quiet machine every thread of a step uses a whole CPU from start to end. If at least 0.4 of a CPU is missing, something else had it. If not, the step goes on, and the shim looks again every 0.1 s.

Measured on a Linux machine with the x86-64 builds, both held to four CPUs with `taskset`, beside programs that never pause. The times are the median and the worst of 24 requests. 0.4.2 ran on 4 threads and got one try at four requests. This was before [guessing ahead](#guessing-ahead), and has not been measured again since.

| Busy programs | 0.4.3 median | 0.4.3 worst | 0.4.2 |
|---|---|---|---|
| 0 | 27 ms | 58 ms | 27 ms |
| 1 | 33 ms | 46 ms | not done in 40 s |
| 2 | 45 ms | 59 ms | not done in 40 s |
| 4 | 153 ms | 219 ms | not done in 40 s |
| 8 | 227 ms | 323 ms | not done in 40 s |
| 16 | 304 ms | 539 ms | not done in 40 s |

0.4.2 does not always do that badly. On the test laptop, a Core i7-1185G7 with Omarchy 4.6.1, both released builds were held to four of its eight CPUs with one busy program. These are the times for four requests in a row, each `makase ask` a process of its own, in three runs of each. The laptop had other work, with a load average of 1 to 6.

| | Run 1 | Run 2 | Run 3 |
|---|---|---|---|
| 0.4.2 | 8034 ms | 2886 ms | 1349 ms |
| 0.4.3 | 506 ms | 698 ms | 654 ms |

With nothing holding them back, the two took turns there over 144 requests each. The median in an open session went from 103 to 87 ms, and of a single `makase ask` from 172 to 148 ms.

With 8 such programs stopped and started 119 times during 300 requests, the slowest request took 334 ms and every reply was the same as on a quiet machine. In 40 runs where 8 of them started while Makase was loading or reading the prompt, the slowest run took 0.54 seconds from start to end.

llama.cpp can repack 4-bit weights into a layout for the CPU's widest vector unit as it loads a model. The repacked copy is private memory on top of the mapped file, and it is made again on every start. The 0.4 model is 4-bit throughout, so the copy is as large as the file. Release builds leave it out. The numbers below are for the 0.4 model and six requests, and `tools/bench.py` printed them.

| | Repack off, as released | Repack on |
|---|---|---|
| Peak memory | 88 MB | 144 MB |
| One `makase ask`, build machine | 48 ms | 64 ms |
| One request in a session, build machine | 25 ms | 23 ms |
| One `makase ask`, test laptop | 66 ms | 80 ms |
| One request in a session, test laptop | 40 ms | 33 ms |

The two builds add the same numbers up in another order, so a few replies in a thousand differ between them. Each was scored separately.

`makase propose '<action json>'` plans from an action and skips the model. Use it to test everything after the model.

### Guessing ahead

The model writes a reply one token at a time and runs once for each, and that was more than half of the time a request took. Reading several tokens in one run costs far less than that many runs. So `src/draft.rs` guesses the reply from the request's own words: the commands, settings and menu entries that share the most words with it, and the bindings its keys and names make. The shim lets the model read the first two tokens of the best guess together with the request. Each one that is what the model would have written is kept, and the rest is dropped. After a guess that was right the next one is twice as long.

A guess never decides anything. The model still picks every token under the grammar. There is one catch: llama.cpp rounds a little differently when it reads several tokens at once, so two choices that are as good as tied could change places. When the first two allowed choices are that close, the shim drops the reply and writes it again one token at a time.

A session also keeps what it has read of the last request. While you type, the next one starts with the same words, and only the new ones are read.

How much it saves depends on what one more token in a run costs. These are 100 requests on four threads:

| | Without | With | Runs of the model |
|---|---|---|---|
| Apple CPU, built for it | 30 ms | 23 ms | 10.1 to 4.0 |
| aarch64 Linux release build, in a virtual machine | 64 ms | 61 ms | 10.1 to 4.0 |

The release builds on the machines of GitHub, over all 752 hand-written requests:

| | Without | With | Runs of the model |
|---|---|---|---|
| x86-64 | 52 ms | 45 ms | 7.7 to 3.6 |
| aarch64 | 89 ms | 87 ms | 7.7 to 3.6 |

These are from before [our own code for the sums](#the-sums). On aarch64 nothing beyond ARMv8.0 was used then, so reading a token cost more than half of what a run does.

`tools/guess-check.py <binary>` runs every test set and a few hundred half-typed requests both ways and fails if one reply differs. CI runs it on both processor types. `MAKASE_GUESS=off` turns all of this off, for that check and for measuring.

### The sums

Most of the time of a request goes into two things. One is multiplying the model's 4-bit weights. The other is attention, in which each new token looks at all tokens before it, so it grows with the font and theme lists. llama.cpp picks its instructions when it is built, and a release is built for the oldest processor it must run on. So `shim/kernels.cpp` does the multiplying with what the running processor has: the VNNI instruction or plain AVX2 on x86-64, and the dot product on ARM. `shim/attention.cpp` does the attention, with AVX2 or NEON.

Both add the numbers up in the order llama.cpp does, so the results are the same to the last bit. That keeps the replies, the test scores and the saved prompt state as they are. There is one exception, and it is in llama.cpp. Once a request has more than 256 tokens in memory, llama.cpp splits the attention of a single token between the threads, and rounds differently for each number of threads. So 0.5.1 could give one reply on one thread and another on three. Ours always gives the result of one thread. With stock lists few requests are that long, and no reply or sureness in the test sets changed. With 150 fonts and 60 themes every request is, and 3 of 217 replies differed from those of 0.5.1 on three threads. None differed from 0.5.1 on one thread.

llama.cpp is not changed. The linker's `--wrap` puts our two functions in front of its own, and a shape they do not know goes on to llama.cpp. Do not add link time optimization over the C++ code. It can turn that off or stop the build, depending on how it is switched on. The checks below notice when our code is not in use.

When Makase starts it does a few made-up sums with our code and with llama.cpp's. If one bit differs, llama.cpp does the work for as long as Makase runs, as with `MAKASE_KERNEL=off`. This takes about 0.1 ms.

Three more checks guard this:

- `tests/kernels.rs` compares every kernel the processor can run with llama.cpp, bit for bit, on made-up numbers. `tools/build-release.sh` runs it, so a new llama.cpp or compiler that rounds in another way fails the build. A changed form of one of the two functions does not compile. The build log names the kernels it compared and the ones this processor cannot run. The machines of GitHub differ, so after a change to a kernel run the build again until its name is among the compared ones.
- `tools/guess-check.py` runs every request once more with `MAKASE_KERNEL=off`. It fails when a reply or its sureness differs, and when our code was not in use.
- CI runs each binary in QEMU on a processor with nothing beyond AVX2 or ARMv8.0, and compares the numbers with those of the processor it runs on.

Ten requests in an open session, the sum of the medians, 0.5.1 against 0.5.1 with this code and nothing else. All are servers of GitHub. The threads are the ones Makase picks.

| Processor | Stock lists | 150 fonts, 60 themes | 300 fonts |
|---|---|---|---|
| AMD EPYC 9V45, VNNI | 1,126 to 674 ms | 2,703 to 1,128 ms | 4,511 to 1,579 ms |
| The same, held to AVX2 | 1,126 to 746 ms | 2,703 to 1,191 ms | 4,511 to 1,641 ms |
| Intel Xeon 6975P-C, VNNI | 1,148 to 751 ms | 3,032 to 1,351 ms | 4,754 to 1,931 ms |
| Intel Xeon 8573C, VNNI | 1,409 to 929 ms | 3,133 to 1,560 ms | 4,929 to 2,245 ms |
| AMD EPYC 7763, AVX2 only | 1,306 to 930 ms | 4,024 to 1,555 ms | 6,498 to 2,111 ms |
| ARM Neoverse N2, dot product | 1,582 to 757 ms | 3,190 to 1,382 ms | 4,666 to 1,948 ms |

A kernel with 512 bits would save another 10 to 23 ms a request on these processors where they have it. It is not here because it needs about 90 lines more, and because 512-bit work can lower the clock of a laptop.

The threads take the rows in pieces, up to four for each thread, as in llama.cpp. So a slow core does fewer of them. With another program on one of two cores this took 8 to 16% less time than a fixed share for each thread. On cores that are all free it took up to 5% more. Not timed yet: any laptop, a processor on battery, and one with fast and slow cores.

## Layout

```
src/action.rs    what the model may say
src/policy.rs    the allowlist, risk tiers and undo methods
src/catalog.rs   the machine's own Omarchy command list
src/lists.rs     the command, theme and font lists, kept between requests
src/grammar.rs   the grammar the model decodes under
src/settings.rs  the settings table: value shapes, ranges and where each one is stored
src/routes.rs    the Omarchy menu entries Makase may open
src/request.rs   capitals, typing slips, the time of a reminder, and replies that do not fit the request
src/words.txt    the words the typing repair knows
src/real.txt     words and program names it must not take for a slip
src/terminal.txt programs that need a terminal
src/draft.rs     guesses at the reply, so the model has to run less often
src/hints.rs     the words, web addresses and file names a reply may copy from the request
src/prompt.rs    the prompt, in the exact form the model was trained on
src/wire.rs      the model's reply formats, JSON and compact
src/guard.rs     words a request needs for a shutdown and other changes with a cost
src/guard/       sentences that fit a plan they do not ask for, searches, and what is left out
src/about.rs     whether a plan is about what the request names
src/notices.rs   requests about notifications, which the model does not know
src/answer.rs    one request from the words to the event, and when a plan is a guess
src/state.rs     questions, and how the desktop is now
src/state/ways.rs  what people call the things that have a key
src/find.rs      the search for where to look
src/follow.rs    requests that go on from the last change
src/switch.rs    things one command turns on and off
src/data/        the phrases, the everyday lines, app nicknames, the commands Omarchy ships, and the index of its manual
src/fit.rs       the dock's modes on this Omarchy, and other replies that need changing
src/clock.rs     a time of day in a reminder as minutes from now
src/talk.rs      the questions and reasons a reply may hold
src/model.rs     loads the model and caches the evaluated prompt
src/threads.rs   how many threads a request gets
src/turn.rs      one process at a time reads the names into the model
src/session.rs   `makase session`: the process the text box keeps while it is open
src/typing.rs    how long a request that is still being typed waits for its plan, and the word it is likely to end in
src/common.txt   the words of the training phrases, the most frequent first
src/fast.rs      requests that name a theme or font and need no model
src/cards.rs     what a card is, and the plan for one
src/cards/       the 339 cards, in seven tables
src/phrase.rs    the phrases that lead to a card, and how a request is held against one
src/sift.rs      which phrases are worth a try for a request
src/slot.rs      numbers, apps, sites, folders and texts in a phrase
src/reader.rs    reads a request with the cards
src/courtesy.rs  polite words, and requests that take something back
src/opening.rs   several things to open in one request
src/gist.rs      a request about windows by its words in any order
src/pair.rs      two things side by side
src/wish.rs      a wish about the look by its words in any order
src/cover.rs     what a request says that the plan leaves out
src/cover/cannot.rs  what Makase cannot do, and the sentence that says so
src/cover/elsewhere.rs  requests about a person, a page, another device or something that was closed
src/cover/back.rs  an order that is taken back in the same line
src/cover/stays.rs  what a request only wants to stay as it is
src/cover/plainly.rs  a few requests in the words of a card
src/cover/rings.rs   whether a reminder, a name or a search of a plan is what the request asked for
src/enter.rs     which Enter a plan takes, and what the box does around it
src/deed.rs      what Makase does without an Omarchy command, passed on to the next seven
src/window.rs    changes a window, goes to workspaces and screens
src/apps.rs      finds, opens and closes apps, sites and folders
src/media.rs     the music player
src/outside.rs   Wi-Fi, VPN, screen off, the charge limit and dictation
src/screen.rs    size, rate and turn of the screen, the cursor, the sound output, the microphone
src/monitors.rs  which other screen a request names
src/level.rs     by how much the sound, the microphone, the light, the text or the gaps should change
src/values.rs    a request about a value of the screen, the text or the sound, by its words in any order
src/timers.rs    what happens later or for a while, a change of a reminder, airplane mode and the trash
src/remind.rs    a new reminder or timer, read without the model
src/facts.rs     the answers of the question cards
src/days.rs      dates, weekdays and how far away they are
src/units.rs     one unit in another
src/asks.rs      questions in other words than the cards have
src/sums.rs      works out a sum
src/talkback.rs  what a card still has to be told
src/pick.rs      the second prompt, where the model picks one of five cards
src/hypr.rs      Hyprland's windows, workspaces and screens, asked on its socket
src/look.rs      a dark or light theme, steps of text size, the dock
src/alike.rs     which cards share words with a request
src/rows.rs      the rows under a plan
src/desk.rs      the keys and menu entries of this desktop, and which ones Omarchy ships
src/misses.rs    the list of failed requests
src/slash.rs     the slash commands
shim/            the C++: a small wrapper over llama.cpp, and our own code for the sums
src/plan.rs      action in, readable plan or refusal out
src/bind.rs      keybinding checks and the Lua line
src/apply.rs     runs a plan, records the undo step
src/files.rs     writes a config file whole or not at all
src/lua.rs       finds the place for a new line in a Lua file, and checks that the file still loads
src/menu.rs      where a menu entry is on this Omarchy
src/renames.rs   commands that go by another name on this Omarchy
src/cache.rs     the rules for the folder the model is in
src/journal.rs   append-only change log
src/system.rs    process and path access, with a fake for tests
src/setup.rs     setup: the model download, the key, the command link, the release notice, removal
plugin/          the Omarchy shell plugin: manifest, the text box, the window kept for it, the setup service, strings
tests/box/       types into the real text box, with stand-ins for Quickshell and Omarchy
tests/everyday/  600 everyday requests and what each should come to
tools/           the release build, the real-model check, the timing bench, the plugin repository publisher, the plugin checks, the update and Omarchy A rehearsals, the check of a new Omarchy release
train/           builds the training data and fine-tunes the model
hf/              the Hugging Face model cards and upload script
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
python train/cut_vocab.py --src models/SmolLM2-135M --data train/data/union.jsonl --val train/data/val.jsonl --target-vocab 6144 --wire 2 --pre smollm --out models/SmolLM2-135M-v6144
for seed in 7 1 2 3 4; do
  python train/finetune.py --base models/SmolLM2-135M-v6144 --data train/data/union.jsonl --val train/data/val.jsonl --out runs/slow-$seed --epochs 1 --lr 1e-4 --seed $seed
done
for seed in 7 1 2 3; do
  python train/finetune.py --base models/SmolLM2-135M-v6144 --data train/data/union.jsonl --val train/data/val.jsonl --out runs/fast-$seed --epochs 1 --lr 2e-4 --seed $seed
done
python train/soup.py --greedy runs/soup runs/fast-* runs/slow-*
MAKASE_LLAMA=llama.cpp python train/to_gguf.py runs/soup/hf makase-f16.gguf
llama-quantize makase-f16.gguf makase.gguf Q4_0
MAKASE_MODEL=makase.gguf python train/eval.py train/testset5.jsonl path/to/makase
```

One build gives about 121,000 rows. That was enough for the 0.8B model of 0.2 and not for a 230M one, which scored 27 misses on the hand tests where the larger model had 18. Three things closed the gap, and none of them is a bigger model. The 135M models of 0.3.1 and 0.4 are trained on the same rows.

- `union.py` runs `build.py` and `rare.py` again with other random seeds. The same checked requests land among other theme and font lists, join other neighbours and get other names swapped in. It adds 8,000 reminders from `remind.py`, whose tasks are made up, because the checked requests held only 72 different reminder messages. It drops the swapped-in rows that call an unknown program a terminal program when the request has no word for it. The result is 496,240 rows.
- One epoch over those rows, where 0.2 ran three over a quarter as many.
- `soup.py` averages the weights of several runs. For 0.4 nine were trained: five at learning rate 1e-4 with seeds 7, 1, 2, 3 and 4, and four at 2e-4 with seeds 7, 1, 2 and 3. They get 98.70% to 98.95% of the validation replies exactly right. `--greedy` kept seeds 7 and 2 at 2e-4 and seeds 4, 3 and 7 at 1e-4, and their average gets 99.1%.

The learning rate has to fit the base. SmolLM2-135M at 3e-5, the rate LFM2.5 was trained with, got 98.31% on validation and missed 23 of the 1,200 rows of the newest test. At 1e-4 it got 98.91% and missed 8. At 2e-4 and 3e-4 validation fell again, to 98.72% and 98.63%. Those numbers are for JSON replies and the full vocabulary. With compact replies and the cut vocabulary the two rates came out even: 98.70% to 98.85% at 1e-4 and 98.74% to 98.95% at 2e-4.

The base matters too. On the validation rows a run from LFM2.5-230M-Base got 98.8%, where runs from the instruction-tuned LFM2.5-230M got 98.6% and 98.7% on nearly the same training rows.

The 0.2 model went from 535 MB to 343 MB by cutting its vocabulary to 32,000 tokens. The scripts for that, `cut.py` and `finetune_cut.py`, are in the tag `v0.2.0`. The 230M model kept its full 65,536 tokens and the 135M model of 0.3.1 kept its 49,152.

`cut_vocab.py` is the cut 0.4 uses. It writes a model directory with a smaller embedding table and a tokenizer numbered from 0, so `finetune.py` runs on it as on any other base and no second training pass is needed. It also writes `makase.json`, which names the reply form the model is for. `finetune.py` and `soup.py` carry that file along, and `to_gguf.py` writes it into the GGUF file as `makase.wire_version` and `makase.prompt_version`, where the binary reads it.

`train/spec.py` and `train/more.py` say in plain words what each rule, setting and menu entry means, and hold the pools of themes, fonts, apps and sites the examples draw from. `train/plain.py` holds short phrasings written by hand, such as "quieter" and "too bright", because the teacher writes full sentences and people do not. It also writes requests from patterns where a name or number can be anything: a remap of any key, a background by any name, a gap of any size. `build.py` joins two or three requests into one row so the model learns to answer with several lines.

`train/names-a.jsonl`, `names-b.jsonl` and `names-c.jsonl` are 420 requests built on Debian package names that no training request contains. `names.py`, which is in the tag `v0.2.0`, wrote them. They test whether the model can copy a name it has never seen. `names-d.jsonl` is a second set of 420 and `reminders.jsonl` is 120 reminders with tasks no training row has. `fresh.py` wrote those two after the last change to the training data, so no model was tuned or picked on them.

`train/testset.jsonl` through `testset5.jsonl` are 752 requests written by hand. The fourth and fifth cover settings, remaps, the menu and requests with several changes. `build.py` drops any training row whose text matches one of them. `eval.py` scores through the real binary, grammar included, so the number is what a user gets.

Rust and Python share `tests/fixtures/prompt.json`, `wire.json`, `wire_v2.json` and `hints.json`. If the prompt, the reply format or the copy rule drifts between the two, a test fails on both sides.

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
- The aarch64 build of 0.4.0 on GitHub's ARM runner, with the 64 MB model. It missed 10 of the 752 hand-written requests, the 8 the x86-64 build misses and two more, "switch themes" and "install node". It missed none of the 840 app name requests and none of the 120 reminders. Under an emulated Cortex-A72 it gave the same three answers as on the runner.
- The update from 0.3.1 to 0.3.2 on the laptop, with `omarchy plugin update --yes` and no shell restart. `bin/makase` was the start script afterwards and `bin/x86_64/makase` had the checksum of the release's binary. `makase --version` said 0.3.2 by the script's path, through the `~/.local/bin/makase` link and from PATH, and a failing subcommand kept its exit status. The update left the model file alone, setup left the link alone, and `makase updates check` found the plugin folder from the new place. Six requests took 189 to 531 ms on 0.3.1 and 196 to 455 ms on 0.3.2 in the same session, so the script costs nothing that shows.
- The 0.4 binary and its model, run from a folder beside the installed 0.3.2, both timed in one sitting. Twelve requests, each a process of its own, took 164 ms in the middle on 0.3.2 and 76 ms on 0.4. The process peaked at 227 MB on 0.3.2 and 87 MB on 0.4. On 0.4 the requests that reached the model took 57 to 124 ms, the ones that only named a theme 5 ms, and the first request after the saved prompt state was deleted 231 ms.
- Twelve requests through one `makase session` there. The ten that reached the model took 29 to 90 ms each and the two that named a theme 0.2 ms.
- The same source built with `MAKASE_REPACK=on`: 86 ms in the middle and a peak of 144 MB.
- "tokyo night", "tokio night theme" and "switch to the nord theme" were planned in 9 to 12 ms with the model file unopened. "tokyo light" and "what is the tokyo night theme?" went to the model.
- "bind super+k to kagi" came back as the web app `https://kagi.com`. "super+c opens claude" stayed the program `claude` on that laptop.
- With the 0.4 plugin files in place, `omarchy plugin validate` and `makase doctor` passed and the shell loaded the new QML folder without an error. The installed release went back afterwards. The laptop was locked for the whole trial, so nothing was typed into the box.
- A request typed into the 0.3.2 text box with the session unlocked. The bar moved, and a typed "undo that" put it back. The processes seen were `bin/x86_64/makase ask` and `bin/x86_64/makase apply`, with no request text on the command line.

## Checked on a real Omarchy 4.6.1 laptop

The x86-64 build of 0.4.4 from CI, run by a script from a terminal. The laptop has 0.4.3 installed, and that stayed as it was.

- Seventeen requests that were only planned. "Turn it off" asked what to turn off. "Shut down" planned a shutdown that needs a confirmation. "My computer is slow", "do not reboot", "close this window", "stop spotify from starting at login", "remove bluetooth from the bar" and "save this look as work" were refused with the reason. "Remind me at 20:15 to call mom", asked at 15:38, came out as 276 minutes.
- "Mute my mic" muted the microphone in 70 ms. The same request again said it was muted already. Undo turned it back on.
- "Mute" and "unmute" for the speakers, then two undos.
- "Always show the dock" and "hide the dock", then two undos, which went back through `always` to `hidden`. "Turn off the dock" was planned as `off` and not applied.
- "Gaps 12, border 3 and rounding 8" wrote four lines in 634 ms, and Hyprland reported all four values. After the undo `looknfeel.lua` was the same as before.
- "Turn on the night light" with `hyprsunset` not running. 0.4.4 came back after 498 ms with `hyprsunset` left running, and undo turned the night light off. 0.4.3 had not come back after 15 seconds, when the script stopped it, though the night light was on.
- `shell.json` was the same before and after the whole run.
- The update from 0.4.3 to 0.4.4 with `omarchy plugin update --yes`, after the release. The plugin was at the release's commit with the release's binary, and the command link gave 0.4.4. The model file, `bindings.lua` and `shell.json` were the same as before. `makase doctor` and `omarchy plugin validate` passed, and six requests got the right plan or the right reply.

### A test build of 0.5.1 on the same laptop

An x86-64 build from CI with everything in 0.5.1 except the shorter wait. It asked after every key instead, which was then dropped for its cost. A script put it and 0.5.0 in the plugin folder in turn, and put the installed 0.4.4 back at the end.

- It typed requests into the real box, applied them with Enter and undid them. All of those checks passed.
- Three window settings in one plan took about 0.25 seconds to apply, where 0.5.0 took about 1 second. After every undo the settings file was the same as before.
- `tools/same-model-rehearsal.sh` from 0.5.0 to the new build passed.

The build with the shorter wait was timed on the laptop through `makase session`, without the box. The numbers are in [the plan while typing](#the-plan-while-typing).

## Typed into on Omarchy 4.6.2, in a virtual machine

Omarchy 4.6.2 from its official image, in QEMU on a Mac, which has to imitate the Intel processor. That makes it slow: a request takes 10 to 100 seconds there, so nothing about speed was learned. 0.4.4 was installed first and the test builds of 0.5.0 came over it with `omarchy plugin update`, from a git repository inside the machine. A script pressed the keys on the machine's own keyboard, `SUPER + CTRL + M` among them, and took pictures of the screen.

- The new box came up after the update without a restart of the shell.
- "Gaps 12, border 3, rounding 8 and bar at the bottom" showed five lines and one Enter applied them. Hyprland and Omarchy reported all five values. "Undo" put back every one.
- "Turn on do not disturb", then "is do not disturb on", then "turn it off". Omarchy said on and then off.
- "Is the bar at the top" was answered while it was typed.
- "Turn wifi off" and "change my password" were refused with three places to look. Down and Enter opened the Update menu.
- "Make things smaller" was marked as a guess.
- "Mute the microphone" said it could not tell how it is now, as the machine has none, and one Enter did not run it.
- "Nord" changed the theme, and "super shift y opens youtube" asked twice before it replaced the binding that was there. Two undos took both back.

Typing there found three faults, which are fixed. Every half-typed version of a request was worked out in turn. A box that had been open for a minute showed no plan until Enter. "How do I lock the screen" planned the lock, so an Enter would have locked it.

## 0.6.0 on Omarchy 4.6.3, in a virtual machine

The image Omarchy's own tests use, with Hyprland 0.57.2, on GitHub's servers with an Intel Xeon 6975P-C or an AMD EPYC 9V74. It has no graphics chip, so the processor draws the screen. A script pressed the keys on a keyboard the system takes for a real one. The box had extra lines in it that write down when things happen.

- The update from 0.5.0 with `omarchy plugin update`, from a repository inside the machine. The new box came up without a restart of the shell. Undo took back a change 0.6.0 had made and then two that 0.5.0 had made, and the config was as at the start. After a restart of the shell it still worked.
- `tools/same-model-rehearsal.sh` from 0.4.4 and from 0.5.0 passed beside it, on x86-64 and on ARM.
- One change, lists of three and of five, a list with the bar in it and a theme did what the plan said. After each undo the settings and the config files were as before.
- The volume went from 50 to 30 and back in one move each. The sound output had no sound card.
- "Make zed the default editor" opened its terminal. The box closed, and the next change went through while the terminal was open.
- 30 screenshots with Hyprland's animations on had no box in them. For 24 of those the machine was held to 1.3 processors, and for 12 of the 24 the kept window was turned off.
- The theme menu and the audio panel opened with the box gone, and one Escape closed each.
- A word typed 25 or 50 ms after the key that opens the box came through whole 40 of 40 times. In 0.5.1 it did in none.
- "Blur off" left the blur on, because the file of Omarchy's glassy dock turns it on again. The box says so.

Medians on the Xeon, with 0.5.1 and 0.6.0 taking turns. In ms unless the row says otherwise. The last three rows are from two other runs.

| | 0.5.1 | 0.6.0 |
|---|---|---|
| The key to the whole box on screen | 279 | 91 |
| The key until it takes letters | 141 | 56 |
| One change, last key to plan, a key every 80, 120 and 180 ms | 155, 157, 153 | 140, 138, 67 |
| A list, last key to plan, a key every 80, 120 and 180 ms | 415, 394, 411 | 236, 123, 42 |
| One change, Enter to applied | 199 | 102 |
| A list, Enter to applied | 402 | 183 |
| One change, undo | 122 | 56 |
| A list, undo | 156 | 91 |
| Processor time of the whole machine, one change at 180 ms a key | 4510 | 3295 |
| Memory of the shell and Hyprland | 559 MB | 615 MB |
| Login service started 1 s before the box, one change | 138 | 129 |
| The same with 150 more fonts | 6749 | 2818 |
| 150 more fonts and a theme that has just arrived | 2763 | 1960 |

With the box closed, both used 40 ms of processor time in 8 seconds.

What is slower than in 0.5.1 is a list of three with something in it Makase cannot do. "Inner gap 4, scale 1.5, order a pizza" went from 266 to 335 ms at a key every 80 ms, and from 188 to 240 ms sent at once, on the EPYC and without the desktop.

### 0.6.1 in the same machine

On the Xeon, with three notifications from `notify-send` on screen each time. The count is what Omarchy's shell said.

- "Clear all notifications" and "dismiss notifications" took it from 3 to 0. "Get rid of this popup" took it to 2, and the newest was the one that went.
- "Show my notifications" and "what was that last notification" closed the box and brought back six.
- "Clear notifications and turn on do not disturb" did both. Undo turned do not disturb off again.
- "Pin this window on top", "float this window", "make this window full screen", "go to the next workspace" and "open my last screenshot" came with the line that says Makase is not sure. One Enter on the first changed nothing.
- "Screenshot and copy to clipboard" showed a plan for one screenshot. It was not applied there.

The wordings were corrected after two reviews. The same requests ran again after that with the same result, on an EPYC, and these ran on another Xeon.

- "Turn push notifications off" turned do not disturb on and left all three on screen.
- "Show notifications" turned do not disturb off when it was on. When it was off, six came back.
- "Mute and clear notifications" turned do not disturb on and took the count from 3 to 0.
- A card sent with `notify-send --transient` and an ordinary one were cleared together. Only the ordinary one was in Omarchy's history file afterwards.
- "Dismiss the slack notification" was refused and changed nothing.

## 0.7.0 in virtual machines

A build from before the last fixes ran with the real box in virtual machines with Omarchy 4.6.3 and 4.5.0. A script pressed the keys. For 4.5.0 there is no public image, so one was made with its installer.

- Each of the 135 cards there were by then was asked for at least once on 4.6.3, and none did the wrong thing. Undo brought the earlier state back wherever it is offered. Values that were at their default are written out after that, such as a text size of 12. Sleep, lock, log out, restart and shut down worked for real.
- The 13 cards that came later, and lists of two or three changes, were asked for on 4.6.3 with `makase ask`, `apply` and `undo` and without the box. All did what they say but "take a screenshot", where nobody was there to pick a part of the screen. "Make everything smaller" changes nothing when the display is at its smallest, and its undo made everything bigger. Now the undo goes back to the size the display had.
- The cards that do what 0.6.1 could do already ran on 4.5.0 and worked. Two small things are wrong there. After "move the bar to the right" the box was gone without a word, because Omarchy makes its bar anew and the box goes with it. Since 0.8.0 [it comes back](#when-the-box-is-taken-away). And undo of "open the wifi panel" opened the panel again if the user had closed it. Since 0.8.0 undo closes the panel, or does nothing when it is closed. Three of the panels were not proven there, because the script left one open.
- 600 pairs of Enter, 90 to 250 ms apart, on an app, a site and a folder. Each pair opened one thing, and no second tap reached the new window. For the site that is what the box counted, as the test page wrote down no keys.
- Brightness, full power, Bluetooth on, the charge limit and dictation ended in a clear message, because the machine lacks the parts.

A later build ran in the 4.6.3 machine for what had changed.

- 60 pairs of Enter, 90 to 250 ms apart, on the clipboard history, the emoji picker, the list of keys, the Wi-Fi panel and a screenshot. No second tap reached the window below or picked anything. In the build before, and in 0.6.0, most of them did. The box was gone 304 ms after the first Enter, and the menu was there after 380 to 420 ms.
- Undo of "mute the sound" after the sound was turned on again by hand left it on.
- "Make the screen brighter" failed for want of a backlight. An undo in the same box said that there is nothing of it to undo and changed nothing. The second one turned the gaps back on, which was the change before.
- Muting, the gaps, full screen, a move to workspace 3 and the bar at the bottom worked with one Enter each, and undo brought all of it back.

The last build ran there too, with a second screen that was made up.

- The cards that had only met the stand-in desktop now ran with the box: the window on one side, closing the windows of this workspace, turning the split, a terminal in a folder, a site in a new window, clearing and showing notifications, and the night light with a number. They did what they say, and undo brought back what it offers to bring back.
- "Make Catcher full screen" worked with the keyboard in the other window. Undo gave back the size and the keyboard. So did a list with "mute the sound" in it.
- "Mute the sound, nah", "go to workspace 3, no" and "close this window, no no" did nothing, with Enter pressed.
- "Close all windows" closed them, and the box went away without "done". A change of font worked, and the box did not say so either.
- "Open the power panel" counted as done, and no panel came up. That machine has no battery.
- "Make the screen brighter" failed for want of a backlight, and the box could not say why, because Omarchy's command does not.
- Undo of a text size that was at its default writes the size 12 out.

Times in three virtual machines, in turn with 0.6.1. Medians in milliseconds, 0.6.1 first. They are from a build before the last fixes, for 36 requests that a card reads, 36 that need the model, 24 lists that cards read and 12 lists that need the model.

| Request | A key every | Last key to plan | Enter to done |
|---|---|---|---|
| Cards | 180 ms | 19, 10 | 85, 59 |
| Cards | 80 ms | 143, 10 | 112, 62 |
| Model | 180 ms | 81, 92 | 87, 51 |
| Model | 80 ms | 157, 158 | 89, 51 |
| List, cards | 180 ms | 22, 27 | 181, 98 |
| List, cards | 80 ms | 182, 21 | 189, 93 |
| List, model | 180 ms | 8, 27 | 181, 80 |
| List, model | 80 ms | 254, 258 | 126, 66 |

- With Enter right behind the last key, a card was done after 103 ms at the slow key and 96 ms at the fast one. 0.6.1 did nothing in 24 such tries.
- Undo took 60 ms for a card, where 0.6.1 took 108, and 188 ms for a list, where 0.6.1 took 243. For a change the model planned it is 48 and 47 ms.
- At a slow key the plan for a request that needs the model comes 11 ms later than in 0.6.1. That has not been traced.
- "Make the text bigger" is the slowest card after Enter, with a median of 152 ms.

## 0.8.0 in virtual machines

Two builds with all parts of 0.8.0 in them ran with the real box on Omarchy 4.6.3, where a script pressed the keys. The first got 68 requests and the second 80. In the first, most of the 11 about windows came to nothing, because the script had left a menu open. They are not the last build. A third, with the follow-ups, the microphone and the box that comes back in it, ran on 4.5.0 as well, see [below](#the-third-build).

- Reminders and timers: two at once, five minutes more, ten minutes less, a new time, one cancelled by its name, one started again, and all of them cleared. Undo brought back what it offers to bring back. One for a minute later was gone from the list when that minute was over.
- "10 minutes and another for 20" became one reminder with the text "20", with a warning. It is two reminders now, and that has not run there.
- Do not disturb for an hour and until a time, 20 minutes longer, and a shutdown that was set, asked about and called off.
- The cursor, the text size, another sound output and the trash did what they say, and undo brought the first three back. A text size at its default is written out as 12 after an undo.
- 20 questions about the computer got an answer without Enter. The weather, the Wi-Fi password and the last notification waited for Enter, and the script did not go on from there.
- "Mute the sound, nah", "close this window, no no" and "remind me about the tea in 5 minutes, scratch that" did nothing, with Enter pressed.
- Windows were swapped, sent to workspace 3, made full screen, floated and closed, and undo put them back.
- Airplane mode could not show anything, because that machine has no Wi-Fi and no Bluetooth.
- The size, the rate and the turn of the screen were not asked for in these runs.

### The third build

It ran on Omarchy 4.6.3 and 4.5.0, about 40 minutes on each, and every check but those named here came out as it should on both.

- Fifty moves of the bar through Makase, and as many by hand, left the box open and the settings of the user as they were.
- After a new font the box came back after 3.3 to 4.5 seconds and said that it was done, and so after the undo. Escape while the font changes keeps the box away on 4.6.3. On 4.5.0 it comes back all the same.
- A theme, a text size, a sound output, a cursor size and a place of the bar that were set by hand after Makase's change stayed as they were, and undo said so. An exact volume and the window gaps went back to the old value in that build.
- "Make it 8" moved an alarm, "make it 30" and "half an hour later" a reminder, and undo went back through each step. A screen that was turned was kept, or turned back by itself, after the box was closed and opened again.
- The microphone moved to another one and back, between three that were made up.
- Cancelling the one timer that is set worked for a shutdown, do not disturb, an alarm and a reminder, and undo set each again. A shutdown that an older Makase knows nothing of was skipped.
- Letters that came 30 ms after the key were all there. Within about a second of a change of the screen they are still lost on 4.5.0.
- Two faults showed there. The power panel had a plan on a computer without a battery. "Wake me at 7" a second time, after somebody took the first alarm out by hand, said that no timer is set. Both are repaired.

### Undo and the last cards of 0.7.0

The real box ran on Omarchy 4.6.3 and 4.5.0 again, with a script that pressed the keys.

- "Remind me in 20 minutes to stretch", "timers for 5, 10 and 15 minutes" and "ping me in 40" were set, and undo took each of them out. An older reminder stayed. When the new one was stopped by hand first, undo said that it is not set any more.
- Seven panels and lists were opened. Undo closed each one that was open. For one that was closed by hand it opened nothing.
- "Switch the sound output" and "next sound output" moved the sound to the other of two outputs that were made up, and undo moved it back.
- A reminder was changed twice, in four ways. The first undo took back the second change and the second undo the first. The times came back to within a minute, because Omarchy counts whole minutes.
- "Mirror my screen" was refused before Enter, because that machine has no screen of its own. With a made-up laptop screen beside it, mirroring went on, and undo turned it off. Nobody has tried it on a laptop with a second screen.
- "Keep this resolution", "looks good" and "yes, keep the new screen size" kept a new size. They were typed 1.5 seconds after the change or later. On 4.5.0 letters typed at once after the change were lost, and the screen went back.
- The 11 cards from the later repairs of 0.7.0 did what they say. Undo put the windows back to the same place and size. "The next workspace" and "the previous one" count from the workspace in use, also for a window that is on another one.

## The everyday requests

`tests/everyday/dev.tsv` has 600 requests in everyday words with what each should come to. They were written for 0.7.0, in two halves. Half a could be read while the phrases were written. Half b was only counted for the first version of 0.7.0. Then its lines were read to find out why 8 plans were wrong without a warning, and five of them are tests now. So its counts are not blind any more, and neither half says how good the plans are for somebody new.

`tools/everyday.py` counts them on a stand-in desktop with the real binary and the real model. A question answered as it should be counts as right.

| | Half a | Half b |
|---|---|---|
| Right | 276 | 272 |
| Right, with a warning | 6 | 9 |
| Wrong, with a warning | 2 | 5 |
| Wrong, without a warning | 0 | 1 |
| Of all wrong ones, those the first Enter runs | 0 | 0 |
| No plan where one was wanted | 16 | 13 |

- Most of the right ones with a warning are requests nothing fits. A plan with a warning is right there, as the user is told. That is so for 1 in half a and 3 in half b. So 5 and 6 plans carry a warning they do not need. Most requests that nothing fits get an honest answer now and no plan.
- Of those without a plan, 12 and 7 ask for something Makase does not do yet, such as the trash. One in half a is "move this window to the left". On the stand-in desktop it is on the left already, and Makase says so.
- "Play the sound through the hdmi" is the one without a warning. It opens the panel where the output can be picked, and the request wanted it switched.
- When half b was still blind, it had 251 right and 8 wrong without a warning.
- Six requests of half b got a second right answer after the plans were read. Three of them ask for airplane mode, which turns Wi-Fi and Bluetooth off here. Without those three, half b has 3 wrong without a warning. The head of the file says which ones and why.
- "What graphics card do I have" in half a got a second right answer too. It opens the page about this computer, until a later version has a card that tells it.
- These are the numbers of an x86-64 server. This build has not been counted on an aarch64 server or an Apple CPU.

0.8.0 was counted on x86-64 with all its parts and the last repairs of 0.7.0 in it. The first Enter runs none of the wrong ones.

| 0.8.0 | Half a | Half b |
|---|---|---|
| Right | 284 | 280 |
| Right, with a warning | 7 | 9 |
| Wrong, with a warning | 0 | 2 |
| Wrong, without a warning | 0 | 0 |
| No plan where one was wanted | 9 | 9 |

In four of the 9 in half a the stand-in desktop is that way already, and Makase says so. That is the right answer. Two more ask for menu entries that the stand-in Omarchy does not have. Before the last repairs of 0.7.0 came in, half a had 286 right and 6 with a warning. "Move this window to the left" ran then, and now Makase says the window is there already. "Skip the intro" has a warning now. Nobody has counted this build on new requests.

A new set of 300 requests was scored on the build before the last fixes, by somebody who had not written the phrases. It had 199 right, 53 wrong with a warning, 5 wrong without one and 43 without a plan, and the first Enter ran none of the wrong ones. Its misses were then read and repaired by rule. All 5 now get the right plan or an honest answer, but that says nothing about new requests. The set is used up.

A second new set of 300 was scored the same way on a later build. It had 205 right, 61 wrong with a warning, 4 wrong without one and 30 without a plan, and again the first Enter ran none of the wrong ones. Its misses were repaired by rule too. So that set is used up as well.

A third new set of 300 was scored on the build after that. It had 241 right, 23 of them with a warning, 14 wrong with a warning, 7 wrong without one and 38 without a plan. The first Enter ran one of the wrong ones. "Jump back to the previous workspace" went one number lower and not to the workspace from before. Its misses were repaired by rule too, and the set is used up.

A fourth new set of 300 was scored on the build after that. It had 213 right, 22 of them with a warning, 8 wrong with a warning, 6 wrong without one and 73 without a plan. The first Enter ran none of the wrong ones. Its misses were repaired by rule too, together with those of 1,200 practice requests, and the set is used up.

Two more new sets of 300 were scored on the build after that. One had 269 right, 6 wrong with a warning, 1 wrong without one and 24 without a plan. The other had 247, 8, 5 and 40. The first Enter ran none of the wrong ones. Their misses were repaired by rule too, so both are used up.

Another new set of 300 was scored on the build after that. It had 253 right, 16 of them with a warning, 4 wrong with a warning, 3 wrong without one and 40 without a plan. The first Enter ran one of the wrong ones. "Open word" opened LibreOffice Writer and did not say that Word is not there. Its misses were repaired by rule too, so it is used up, and the last build needs a count on another one.

The cards answer 476 of the 2,189 labeled requests in `train/`, none of them wrong. In 0.7.0 it was 462. With the model for the rest, 2 of the 752 hand-written ones and 9 of the 477 with a typing slip came out wrong in 0.7.0, and none of the 960 with app names and reminders. On aarch64 it is 4 and 10.

## The sealed test

150 requests, 100 from Omarchy's discussions and 50 from its issues, drawn at random by another AI model and set aside before the work on 0.5.0. Both versions answered them against a stand-in desktop that repeats what the virtual machine said. A model of another maker judged each request with each plan, in random order, without the version and without the warning.

| Of 150 | 0.4.4 | 0.5.0 |
|---|---|---|
| Wrong plan, no sign of doubt | 103 | 12 |
| Wrong plan, marked as doubtful | 0 | 83 |
| Right plan, or part of it | 6 | 5 |
| No plan | 41 | 50 |

- 44 of the 103 and 3 of the 12 were changes that take a second Enter anyway.
- 4 of the 5 right or partly right plans of 0.5.0 had a mark they did not need. Five are too few to say how often that happens.
- Most of these requests ask for things Makase cannot do. The test shows what happens then, and not how well Makase does what it can.
- 0.5.0 listed places to look for 40 requests. 16 of the lists had a row that helped, where the plan was for four in ten of all the requests it refused or doubted.
- 27 replies without a plan missed the point. Since the test a reply the model is not sure of says so, which covers 23 of them. The plans are the same as before.

The set has been read now, so the next change to what Makase plans needs a new one. 0.6.0 had no such test, because it was not meant to change any plan. 2,188 finished test requests, 586 that go on from a change and 1,321 half typed ones got the same answer as from 0.5.1, on x86-64 and on ARM.

0.6.1 changes plans, and its author has seen no result of a new sealed test. 2,189 finished test requests got the same event as from 0.6.0 on both processor types, except "what's 17 times 23". On 178 everyday requests that were read while it was built, asked of a stand-in desktop, 14 got a wrong plan or answer without a warning from 0.6.0 and none did from 0.6.1. That set says what was fixed and not how 0.6.1 does on new ones.

## Not checked yet

`makase undo` right after Makase was installed is tested against a fake only.

1. The text box of 0.5 or a later release with a person typing, on a computer of their own. In the virtual machines the keys were real key events and a script pressed them. `/settings` is 61 names in one wrapped paragraph there, and no person has said whether they can read it.
2. The updates to 0.4.0, 0.4.1 and 0.4.2 on a real desktop. The one from 0.3.2 straight to 0.4.3 ran there, with the download of the 0.4 model.
3. The aarch64 build on an ARM Omarchy desktop. CI covers the binary and the model on ARM Linux. The text box, the key and the settings code are the same on both processor types, and nobody has run them on an ARM desktop.
4. 0.4.2 on Omarchy A. `tools/omarchy-a-rehearsal.sh` runs it against stand-ins written from the port's scripts. Nobody has run this release on a device, and the port has not released the commands it needs. The text box, the key and setup were written for Hyprland and are untried on labwc. `/settings` lists the Hyprland settings there too, though that desktop has none of them.
5. Bluetooth, the microphone, brightness and the battery since 0.5.0, and speakers with 0.6.0. The virtual machines have none of them. 0.4.4 muted and unmuted a microphone on the laptop.
6. `install.sh`, the source build path, on a real desktop.
7. The text box when the desktop changes between the plan and Enter. `tools/update-rehearsal.sh` checks that `apply` stops and returns the new plan. Nobody has looked at the box showing it on a real desktop.
8. Every setting line, key remap, window action, menu entry and autostart line on a real Hyprland. Three were applied and undone on the laptop with 4.5, and the gaps, the border width and the corner radius with 4.6.1. The rest are written from the 0.56 and Omarchy 4.5 sources and tested against a fake.
9. What `omarchy toggle bar on` does. It sets a flag named `bar-off`, so Makase only uses the plain toggle for now.
10. Most changes on Omarchy 4.6. The ones listed above for 4.6.1, 4.6.2 and 4.6.3 were applied there. The command list and the menu of 4.6 are in `tests/fixtures`, the tests plan against both, and `makase doctor` passes on a 4.6.1 laptop. The author of the fix for the renamed commands applied and undid a dock change on 4.6.0, with a build of that fix. `makase doctor` lists any rule the installed release lacks, and Makase refuses those by name.
11. The kept window on a computer with a graphics chip. Look there at the first letters typed after the key, at a game or a video in fullscreen with the box opened over it more than once, at variable refresh, at sleep, at a monitor pulled out, and at an input method such as fcitx5.
12. 0.6.0 or a later release on any laptop, on battery, or on a processor with fast and slow cores. No time in these notes is from such a machine with 0.6.0 or later.
13. 0.6.0 on Omarchy 4.5 and with two monitors. The kept window and the volume had tests of their own there, before everything was put together.
14. The notification requests on Omarchy 4.5, and on a shell that lacks the commands. The source of 4.5.0 has them, and the refusal is tested with a made-up shell.
15. The code for processors with AVX-VNNI and no AVX-512, in 0.6.0 as it is released. None of GitHub's machines was one. Makase compares it with llama.cpp's own code at every start.
16. What 0.7.0 does with a charge limit, dictation, a screen that is really off, and a second monitor that is not made up. The virtual machines have none of these.
17. "Keep the screen awake for 3 hours" on a real Omarchy. It is the one card of 0.7.0 that no virtual machine could show.
18. Another sealed test. Nobody has run 0.7.0 or 0.8.0 on requests that were written after it was done.
19. The rate of the screen in the merged build of 0.8.0. It ran on a build of its own.
20. In 0.8.0, the size, the rate and the turn of a real screen, a laptop with a second screen, airplane mode with real Bluetooth, a sound output that is not made up, another microphone, and the level of a microphone.

## Not built yet

- Cursor and icon themes, and a night light temperature. Makase hands these off.
- Turning something else than do not disturb on or off for a while, or at a time.
- A forecast, the weather in another place, and sums with units.
- Keybindings that run a shell command or type text.
- Opening something at a time, or a change when something happens, such as "when I plug in my headphones".
- An answer to most questions of the model. After "Which theme?" the user types the full request again. Only "In how many minutes?" and the questions of the cards take [an answer](#the-answer-to-a-question).
- Trying a value with the arrow keys before it is applied.
- An AUR package.
- A build for x86-64 CPUs without AVX2.
