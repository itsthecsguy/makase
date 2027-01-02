# Changelog

## 0.8.0

Not released yet.

Makase can now change the resolution, turn do not disturb on for a while, shut down later and answer questions about your computer. When a detail is missing, it asks, and the next thing you type is the answer. The model is still the one from 0.4.0, so the update downloads nothing.

- **The screen.** "Set the resolution to 1080p", "1080p at 60 Hz", "rotate the screen to the left". The change goes back after 15 seconds unless you press Enter to keep it. Esc takes it back at once. It cannot be part of a list.
- **Cursor, sound output and microphone.** "Make the cursor bigger", "play music on the TV", "switch to my headphones", "use the usb mic". The ones about sound opened the sound panel in 0.7.0.
- **The microphone, and by how much.** "Mic to 80" and "lower my mic" set how loud the microphone is, and "what is my mic level" tells it. "Turn up the volume 20", "a bit quieter, maybe 10 less", "the text 20 percent bigger" and "half the gaps" count from how it is now.
- **For a while, or later.** "Do not disturb for an hour", "do not disturb until 5pm", "shut down in 20 minutes", "don't shut down" and "wake me at 7". After you set do not disturb or a shutdown, "make it 2 hours" and "cancel it" are about that timer. "Notifications off for an hour" ends by itself now too. A restart or a logout ends these timers. A shutdown whose time passes while the computer sleeps does not happen.
- **Reminders that are set.** "Add 5 minutes to the timer", "move the reminder to 6pm", "cancel the pasta timer" and "how long is left on the timer". If several fit, Makase asks which one. "Cancel the timer" ends whatever is set, a shutdown or an alarm too, and undo sets it again. "What timers do I have" lists all of them. In 0.7.0 you could only clear all reminders.
- **Timers in more words.** "Ping me in 40", "1h20 timer, render", "quarter to three", "timers for 5, 10 and 15 minutes". The plan says at what time the reminder comes.
- **Reminders on other days.** "Remind me friday at 2pm", "in 3 days" and "on the 14th of january" work, up to 400 days ahead. Such a reminder comes back after a restart.
- **Two screens.** "Mirror my screen to the projector", "don't mirror, extend it", "turn the laptop screen off" and "1080p on the external monitor".
- **Removing an app.** "Uninstall steam" and "get rid of steam" open Omarchy's menu for it.
- **The trash and airplane mode.** "Empty the trash" says how many files go and takes two Enters. "Airplane mode off" turns on only what was on before. In 0.7.0 it turned on both Wi-Fi and Bluetooth.
- **Questions.** The weather, disk space, memory, the graphics chip, the processor and how hot it is, how long the computer has been on, where the sound goes, Bluetooth devices, screens, updates, days until a date, the address, the Wi-Fi network and its password, the time in a city, the last notification, sums, and two questions in one line. The weather comes from wttr.in through Omarchy's own command, and only after Enter. The password and the notification also wait for Enter, and Makase writes them to no file. "Memory usage" opened the list of processes in 0.7.0 and now tells the numbers. "What did the last notification say" put the last few back on screen and now has the text in the box.
- **Makase asks for what is missing.** "Rotate the screen" gets "Which way?", and "do not disturb for a while" gets "For how long?". In 0.7.0 the second one turned it on with no end. The next thing you type may be the answer, such as "left" or "two hours". The words of the question are selected, so you can type right over them.
- **What it cannot do.** "Mute everyone in the meeting" and "make the font on slide 4 bigger" get one sentence that says so, and no plan.
- **Longer lists.** "Open firefox and set the gaps to 12" works, and so do other lists that mix what Makase reads by itself with what the model reads. A part that nothing reads is named, and the plan takes two Enters.
- **Going on from a change.** After "make the cursor bigger" type "a bit less", after "wake me at 7" type "make it 8", and after "switch to my headphones" type "the other one". It works in a box you open again within five minutes, too.
- **Undo keeps what you did by hand.** If you have set the theme, the font, the bar, the volume, the window gaps, the sound output or the cursor another way since, undo leaves it and says so.
- **Undo takes a reminder back.** Type undo after "remind me in 20 minutes" and that reminder is gone. The others stay. After two changes of one reminder, typing undo twice brings back the first time. After "next sound output" the sound goes back too, and undo no longer opens a panel you have closed.
- **The box comes back.** Omarchy starts its shell again for a new font, and the box used to be gone without a word. Now it comes back after a few seconds and says how it ended.
- **When something is wrong.** "That's not what I wanted" tells you what the last change was and how to take it back. "My computer is slow" and "there is no sound" show where to look.

What to know before you update:

<!-- NUMBERS-0.8.0: count again on the released commit, and say on what that build ran. -->
- Of 600 everyday requests in the tests, 579 get the right plan or the right answer. 2 get a wrong plan with a warning, 1 gets a wrong one without a warning, and 18 get none. The first Enter runs none of the wrong ones. All 600 were looked at while 0.7.0 was made, so your own words will do a little worse.
- A new size, rate or rotation of the screen was tried in virtual machines only. If the picture is gone, wait 15 seconds and it comes back.
- "Wake me at 7" is a reminder on the screen and no alarm clock. The computer has to be on and awake, and the screensaver covers it.
- Only do not disturb, a shutdown and a reminder take a time. "Mute the sound for ten minutes" still mutes it until you turn it on again, and the box says so.
- The weather is the one now, for the place in Omarchy's settings. Makase has no forecast and no other city.
- No laptop has run 0.8.0 yet.

## 0.7.0

Makase can now open your apps, sites and folders, control single windows and workspaces, and work your music player. It shows what it found while you type, and a clear request takes one Enter. The model is still the one from 0.4.0, so the update downloads nothing.

New things to ask for:

- **Windows.** "Make this window full screen", "keep it on top", "let this window float", "move this window to workspace 3", "minimize this window", "make this window bigger", "center this window". A tiled window floats to get to the center. It is always the window you were in when you opened the box, and the box shows its title. Undo puts the window back. "Close this window" takes two Enters, because no undo brings back what was in it.
- **The window of an app.** "Move Firefox to workspace 2", "minimize Spotify", "keep the calculator on top". And for the window you are in, "make it wider", "put these side by side", "swap the two windows" and "move this to an empty workspace".
- **The window on one side.** "Close the window on the left", "make the right one wider" and "close the windows on this workspace". "Notes on the left, browser on the right" opens both, or moves them if they are open.
- **Workspaces and screens.** "Go to workspace 3", "next workspace", "go to the other screen".
- **Apps, sites and folders.** "Open firefox", "go to slack", "close spotify", "open youtube", "open my downloads", "open the last screenshot". A typing slip in the name is fine when only one app fits. Several at once work too, as in "open Firefox and Spotify", and so does an app by what it is for, such as "the notes app".
- **Looks.** "A green theme", "no gaps and no borders", "more space between the windows", "round corners".
- **A terminal in a folder, and a site in a new window.** "Open a terminal in my projects folder" and "open google scholar in a new window".
- **Reminders in more words.** "Remind me at half past three", "set an alarm for 5:15", "pasta, 11 minutes", "set a timer for half an hour, tyre sealant" and "wake me at 7". A reminder can be as far away as the end of tomorrow. A reminder is a note on the screen, so the last one comes with a warning. Makase cannot change or remove one reminder yet, and it says so.
- **A window by its title, and where things went.** "Go to the window with the map" looks at the titles of your windows. "Where did my browser go" goes to it, and "which window is this" tells you.
- **More to open.** "I need somewhere to type" opens the editor, "what can I use to edit photos" an app for it, "how old is this computer" Omarchy's About page, and "show me the menu" the Omarchy menu. "Open word" opens LibreOffice Writer and says that Word is not on this computer.
- **Two screens with the same picture.** "Show my screen on the projector too" mirrors the laptop and "stop mirroring" ends it. Both take two Enters.
- **Your own files.** "Find the letter from the bank" and "open my cv" open the file manager, because Makase cannot search for files. The plan says so.
- **Searches.** "Search for red shoes" opens Google in your browser, and "search youtube for lofi" or "look on youtube for lofi" opens YouTube. About 40 more sites work the same way, such as Google Scholar, Amazon and Wikipedia, and "directions to the airport" opens Google Maps. So these words leave your computer, and the plan shows the address first. When you named neither the web nor a search, as in "find out when the next full moon is", it takes a second Enter.
- **Notifications.** "Clear the notifications" and "show me the message that just went away".
- **Music.** "Pause the music", "next song", "skip ahead 30 seconds", "what song is this".
- **The system.** "Update my computer" opens Omarchy's update and "change the time zone" opens the list of time zones. "Airplane mode" turns Wi-Fi and Bluetooth off, and "airplane mode off" turns both on.
- **A site on the whole screen.** "Watch youtube full screen" opens the site and makes its window full screen.
- **And more.** A see-through or solid bar, Wi-Fi on and off, disconnecting a VPN, turning the screen off, a charge limit for the battery where the computer has one, dictation, "use a dark theme", "make the text bigger", and the panels for Wi-Fi, Bluetooth, sound, power and the calendar.

How the box works now:

- **Rows while you type.** Under the plan are up to three other things you may have meant: something Makase can do, one of your own keys, a menu or a page of the manual. Press Down and Enter to pick one, or click it.
- **One Enter for a clear request.** When your words leave no doubt and undo can reverse the change, or nothing is lost by it, the first Enter does it, also when you press it before the plan is there. Everything that cuts a connection, ends something or cannot be taken back still takes two.
- **Fewer requests need the model.** Makase reads most everyday wordings by itself now, short forms such as "pls" and "asap" included. Chat spelling works in lists too, as in "vol up n brightness down". Those plans are there a few milliseconds after the last key, and they work while the model is still downloading.
- **More warnings.** The box tells you when the plan leaves out something you said, such as another screen or a time, and when none of your words asks for what the plan does. It also asks for a second Enter when a reminder has an order in it, as in "remind me in 10 minutes to stretch and dim the screen", or should come back every hour. Makase reminds you once.
- **What a plan leaves to you.** "Set the resolution to 1080p" opens the panel for the screen and says that the number is not in the plan.
- **Reasons are only reasons.** "Mute the sound, my head hurts" only mutes, and "lock it, delivery guy is at the door" only locks. It works without the comma too, as in "the phone is ringing mute the music".
- **A change that should end by itself.** Makase cannot do that yet. "Mute the sound for ten minutes" mutes it, and the box says that the ten minutes are not in the plan. It does the same for do not disturb and for keeping the screen awake.
- **Taken back in the same line.** "Mute the sound, nah" does nothing, and neither does "restart, no forget it, I haven't saved" or "do not ever go into full screen". "Mute the sound or pause the music" shows one of the two with a warning.
- **"It" is what you named.** "Put the bar on the left and make it transparent" is about the bar, and "Spotify is annoying, close it" closes Spotify.
- **Honest answers.** "Mute the sound as soon as the lecture starts" changes nothing and says that Makase cannot wait, and "close every window I haven't used since yesterday" closes none. A sum, the weather or the time in another city gets no answer, but the first row offers a web search for it. When you ask for more than Makase can look up, such as how old the battery is, it says so and tells you what it knows. For the Wi-Fi password it shows the command that prints it.
- **Measured from now.** "Make the sound half of what it is now" and "double the brightness" start from how it is set.
- **What is wrong, and no order.** "The screen is all orange" turns the night light off, "this white theme hurts my eyes" picks a dark one, and "why is this thing so slow" shows what is running.
- **Reminders in full.** The model dropped a word of a long reminder at times, as in "bring my gym" for "bring my gym shoes". The word comes back now.
- **More questions.** "What's open", "which workspace am I on", "how many screens are there", "am I recording", "how much disk space is left", "how much memory is in use", "what's my IP address", and "battery percentage" without a verb. "How do I copy and paste", "how do I switch between windows" and "which key locks the screen" name the key, as it is bound on your computer.
- **Done sooner.** For the sound, the bar, the dock, the gaps and the corners, Makase says "done" once it sees the change, and no longer waits for the notice Omarchy shows after it. In a list, changes to different parts of the desktop run at the same time.
- **A second tap on Enter does no harm.** A box that opens an app, a menu or a screenshot keeps the keyboard for 300 ms. Before, the second tap could paste from the clipboard history into the window below.
- **A list of what did not work, if you want one.** `/misses on` keeps the requests that came to nothing in a file on your computer, at most 200 of them for 30 days. It is off until you turn it on, and it is never sent anywhere. `/misses` shows it and `/misses clear` deletes it.

Fixed:

- Undo of a mute, the night light and other switches looks at how the switch is set now. If you set it back by hand, undo no longer flips it again.
- If a change could not be made and you type undo, Makase says that there is nothing of it to undo. Before, it took back the change before that one.
- Undo of "make everything smaller" puts the display back to the size it had. Before, it made everything bigger when the display was at its smallest already.
- A box that comes back by itself after a change that failed takes no Enter that was meant for another window. Every plan in it has to be on screen first.

What to know before you update:

- Of 600 everyday requests written for this release, 563 got the right plan or the right answer. 1 got a wrong plan without a warning, and it does not run on the first Enter. All 600 were looked at while the release was made, so your own words will do a little worse. When the plan is not what you meant, Esc leaves everything as it is.
- In virtual machines the plan for an everyday change was there 10 ms after the last key, where 0.6.1 took 19. When the keys came fast it was 10 ms against 143. The change was done 59 to 62 ms after Enter, where 0.6.1 took 85 to 112.
- For a request that needs the model, the plan came 11 ms later than in 0.6.1 at a slow key and at the same time at a fast one. The change was done 51 ms after Enter, where 0.6.1 took 87 to 89. All of these are medians of 36 requests, from a build before the last fixes.
- Screenshots, menus and panels start 0.3 seconds later than in 0.6.1. That is the time in which a second tap on Enter does nothing.
- "Turn it on" and "turn it off" right after a change need their plan on screen for 0.4 seconds now.
- On Omarchy 4.5 your own keys are shown in the rows and cannot be run from there.
- 0.7.0 ran on Omarchy 4.6.3 in a virtual machine, and a build from before the last fixes on 4.5.0. A script typed into the box and asked for each new thing at least once. Those machines have no battery and no real second screen, so a charge limit, dictation and two monitors are not tested. No laptop has run 0.7.0 yet.

## 0.6.1

Makase can clear, dismiss and show notifications now, and it warns you when a plan is about something else than you named. The model is still the one from 0.4.0, so the update downloads nothing.

- "Clear all notifications" offered to delete every reminder. Now it clears the notifications. "Get rid of this popup" dismisses the last one, and "show my notifications" or "what was that last notification" puts the last few back on screen. All three also work as a part of a list, such as "clear notifications and turn on do not disturb".
- "Hide notifications", "mute notifications" and "turn off push notifications" still turn on do not disturb. "Show notifications" turns it off when it is on, and shows the last few when it is not.
- Clearing takes one Enter and has no undo. Omarchy keeps what was cleared and shows the last six again, without their buttons. A notification its sender marked as transient is gone.
- Makase cannot delete the notification history, and it cannot clear the notifications of one app only. It says so for both. "Dismiss the Slack notification" used to turn do not disturb on or off.
- "Pin this window on top" planned to move the dock to the top, and "float this window" to change every new workspace, both without a warning. When a request names one thing and the plan changes another, the box now says it is not sure and takes a second Enter. Makase still cannot move, float or pin a single window.
- Makase only plans to delete all reminders, reset the bar or remove a theme when the request names them.
- "What time is it in Tokyo" and "what's 17 times 23" were both answered with the time here. Makase now says that it only answers questions about this desktop. So it does for your Wi-Fi password and for how many notifications you have.
- "Screenshot and copy to clipboard" and "capture a region and copy it" took two screenshots. Now they take one and copy it. "Take a screenshot, copy it" no longer warns that something was left out.

On x86-64 and on ARM, 2,189 test requests got the same plan and the same warning as from 0.6.0, but for "what's 17 times 23", which is one of them. On Omarchy 4.6.3 in a virtual machine a script typed the notification requests into the box with real notifications up, and they did what the plan said. No laptop has run 0.6.1 yet.

## 0.6.0

The box opens faster, the plan is there sooner after the last key, and a change takes about half as long to apply or undo. A screenshot no longer has the box in it, and music no longer cuts out when you set the volume.

0.5.1 has a tag on GitHub but never went out as an update. If you come from 0.5.0, everything under 0.5.1 below is new for you too. The model is still the one from 0.4.0, so an update from 0.4 or 0.5 downloads nothing.

What you notice first:

- The box is there sooner after the key, and words you type right away keep their first letters. A word that began 25 or 50 ms after the key came through whole in 40 of 40 tries. In 0.5.1 it did in none.
- The plan is there sooner. Makase no longer waits after every key, and while you are in the middle of a word it reads ahead what the word will most likely be. The model itself is faster too, because Makase now uses what your processor can do. With less than about 110 ms between two keys the gain is small for one change and still large for a list.
- A list such as "gaps 12, border 3 and rounding 8" gains most. Makase reads each part once and not again with every key.
- Changes and undo take about half the time. Hyprland reads its config once for a change, where it was twice.
- The first plan after login comes sooner when you have many fonts. A box that you open while Makase still gets ready goes on from what is read already.
- The box closes before a screenshot, a menu, a panel, the About window, the screensaver and the lock screen. In 0.5.1 it was in every full screenshot. If one of these fails, the box comes back with your words and the reason.
- "Make zed the default editor" opens a terminal when Zed is not installed. The box stayed on top of it and nothing else could be changed until you closed it. Now the box goes away and the next change works. While the install runs, undo says so and changes nothing. If you called it off, undo goes to the change before it.
- "Volume 40%" went down to 0 and up again. Now it goes to the level in one move, and so does undo.

| Milliseconds | 0.5.1 | 0.6.0 |
|---|---|---|
| From the key to the whole box on screen | 279 | 91 |
| From the key until it takes letters | 141 | 56 |
| One change, last key to plan, a key every 180 ms | 153 | 67 |
| The same, a key every 80 ms | 155 | 140 |
| A list, last key to plan, a key every 180 ms | 411 | 42 |
| The same, a key every 80 ms | 415 | 236 |
| One change, Enter to applied | 199 | 102 |
| A list, Enter to applied | 402 | 183 |
| One change, undo | 122 | 56 |
| 150 more fonts, 1 second after login, one change, last key to plan | 6749 | 2818 |

These are medians from a virtual machine with Omarchy 4.6.3 on an Intel server, with no graphics chip. 0.5.0 was not in these runs. No laptop has run 0.6.0 yet.

Fixes. The seconds here come from tests of each fix by itself.

- Makase said "applied" for a setting or a key that Hyprland 0.57 refused, and left the line in the file. It takes the line out again now and tells you why.
- When another program saves the same Hyprland file or `shell.json` while Makase makes a change, that program's lines stay. A save in the very same instant can still get lost, which happened in 1 of 391 tries in a test.
- If Makase is killed in the middle of a change to your Hyprland files, `makase undo` can take it back.
- An exact volume that started above 100% ended too loud. It ends where you asked now. On Omarchy 4.6 and newer an uneven balance of left and right stays, unless you go to 0%.
- On a computer without a Bluetooth adapter, "is bluetooth on" took 2 seconds, and turning it on took 9 seconds to fail. Both are answered at once.
- When the sound, power profile or battery service hangs, Makase gives up on a question about it after 10 to 20 seconds. Every later request in the open box used to wait behind it.
- At login the model comes first and the look for a new release last. A connection that hangs held up the first download of the model for 20 seconds.
- Makase took a slow computer for a busy one and went on with a single thread. It keeps all its threads now.
- A background named by a part of its name is found faster in a folder with thousands of pictures.
- When something else in your config sets the same thing as your change, Makase says so about a quarter of a second sooner.

What got slower or takes more:

- A list of three with something Makase cannot do in it can take up to 1.3 times as long. "Inner gap 4, scale 1.5, order a pizza" went from 266 to 335 ms at a key every 80 ms.
- An empty window stays open so that the box can open fast. It takes about 55 MB of memory on a 1280 by 800 screen, and more on a larger one. `touch ~/.local/state/makase/no-kept-window` and `omarchy restart shell` turn it off, and the box then opens as it did before.
- With two monitors the empty window is on one of them. On the other the box opens as slowly as before, and the second opening in a row there is slower, once. Over a fullscreen or maximized window, and on Omarchy 4.5, the box always opens the old way.
- The empty window is called `makase-kept`. A Hyprland layer rule you wrote for `makase` no longer reaches the box most of the time.
- The box does not say "Done" for a screenshot and the other things it closes for. It also does not tell you when an install in a terminal fails.
- A question that takes more than 10 seconds to read from the desktop gets no answer, even if one was on its way.
- When your Hyprland config has an error of its own, the first change after it came up makes Hyprland read the config three times.
- On Omarchy 4.5 the sound still cuts out for a moment when the right side is louder than the left.
- With very long font and theme lists a few requests can get another reply than in 0.5.1, where the reply could depend on how many threads were free.

On x86-64 and on ARM, 2,188 test requests got the same answer as from 0.5.1. A script typed into the box on Omarchy 4.6.3, applied changes and undid them. The update from 0.5.0 ran there too. No computer with a graphics chip has shown the new window yet, and no person has typed into this version.

## 0.5.1

Makase plans the opposite of what you asked less often, shows the plan sooner and applies several settings at once.

What it plans:

- "Hide the bar when not in use" showed the bar, "don't disturb me" turned do not disturb off, and "turn on the night light because it's not light outside" turned it off. A "not" is now read with the words it belongs to.
- "Remind me tomorrow to call Sam at 9" rang tonight. "Remind me at 10 to 5" rang at 10. Both are right now, and "tomorrow morning at 6" is no longer refused as too far away.
- A key can open an address you typed, such as `https://192.168.1.1`. The end of the address was cut off.
- "No more" after "brighter" went brighter again. Now it tells you how to undo.

Speed:

- The plan shows 100 ms after the last key, where it was 150 ms. A key typed while the model runs stops it, so work for old words is cut short. On the i7-1185G7 test laptop the time from the last key to the plan went from about 190 to 150 ms. It costs about the same processor time at normal typing speed, and 0.2 s more per request at a key every 80 ms.
- Settings that stand next to each other in a plan are written together and Hyprland reloads once. Three of them took about 1 second on that laptop and take 0.25 seconds.
- After you install or remove a font, less is read again before the next request, unless the font comes early in the list.

Keys and undo:

- SUPER + GRAVE, Page Up, Page Down and Caps Lock read as free when they were taken. The plan shows what they replace now.
- A plain comma, an arrow or Shift with a letter can no longer be bound, because that took the key from every app.
- One undo that failed blocked every older one. After three failures undo names the change that comes next, and a fourth try goes on to it.
- Undo and a change of the box's own key only touch lines that are just as Makase wrote them. If you edited one, Makase names the line and leaves it alone.
- `makase setup --key` could leave the box with no key at all. Undo gives the box its old key back.
- Undo of a volume change that ran into 100% goes back to the volume from before.
- A 24-hour clock on a bar format such as `hh:mm AP` came out as `hHH:mm`.

The box:

- After you closed the box during a change and opened it again, Enter could apply a plan for words that were no longer in it. Now the old change ends on a line of its own below, and your words and their plan stay.
- "Not sure that is what you meant" stays above a plan that comes back because the desktop changed.

First run:

- A model download that drops goes on by itself from where it was. It used to end with an error, and one that went silent could wait for an hour.
- Theme and font names and many questions are answered before the model is there.
- A problem with the key at first login no longer stops the download.
- With about 380 fonts or more, every request that needs the model failed with "the request is too long". They work now. With that many fonts the model sees only part of the list, so it may say that a font you have is not installed.

Taken out: `makase grammar`, `makase find` and `makase compact`, which nothing used.

A test build with all of this except the shorter wait ran on an Omarchy 4.6.1 laptop. A script typed into the real box there, applied changes and undid them. The build with the shorter wait was timed on the same laptop without the box.

On the written test requests it misses the same ones as 0.5.0. The model is still the one from 0.4.0, so an update from 0.4 or 0.5 downloads nothing.

## 0.5.0

Makase tells you when it is guessing, answers questions about your desktop, and shows where to look for what it cannot do.

When it is not sure:

- A plan that may not be what you meant says so above the plan, "Not sure that is what you meant. The closest plan is:", and takes a second Enter. The model always writes the nearest thing it knows. Now Makase looks at how sure it was of it.
- "Don't dim the screen" and "stop hiding the bar" are read for the "don't" and the "stop". A plan that would do what you asked it not to do says so.
- When one part of a request has no plan, the box names the part that is left out.
- A question or a refusal that is only a guess says that too. "That font is not installed" was an answer to requests about something else.

Questions:

- "Is Bluetooth on", "what theme is this", "how much battery do I have left" and "when does the screen lock" are answered from your desktop as it is now. The answer appears while you type, and nothing changes.
- "How do I take a screenshot" and "what does super+k do" are answered with the key, read from your own keybindings. A plan for something that has a key names the key.

Where to look:

- When Makase cannot do something, or is not sure, it lists up to three places: a key, a menu, or a page of the Omarchy manual. Down and Enter open one. The search runs on your machine, over your menu, your keys and the headings and words of the 4.6.2 manual.

What it does:

- One request can hold up to eight changes, where it was three. "Gaps 12, border 3, rounding 8 and bar at the bottom" is one plan.
- After a change you can go on from it: "a bit more", "no, left", "make it 12", "turn it off".
- "Turn off the night light" turns it off. Omarchy's own command for it is a switch that goes the other way when it is off already. The same goes for do not disturb, the screensaver, suspend, the bar, the gaps and the square window. If it is that way already, Makase says so and does nothing.
- After it changes a setting Makase reads it back, and tells you when something else in your config overrides it.
- The empty box shows three examples.
- Typing brings the model back when the box has been open for a while. It took an Enter before.
- When you type faster than the model answers, only the newest version of the text is worked out.

How well it does this was measured on 150 requests taken from Omarchy's public discussions and issues. They were set aside before the work on this version began, and I did not look at them until the plans were final. Another AI model judged the plans, without knowing which version made them or whether it had warned. Most of these requests are for things Makase cannot do. 0.4.4 showed a wrong plan and no sign of doubt for 103 of the 150. 0.5.0 did so for 12. Only 5 of the 150 got the right plan from 0.4.4 and 4 from 0.5.0, so this says little about the requests Makase is made for. On the 752 written ones, about 1 in 100 right plans now gets a warning it does not need. The list of places to look is the weak part: of the 40 it showed, 16 had a row that helped. One thing changed after this test. A question or a refusal that is a guess says so now, and no plan came out differently.

It ran on Omarchy 4.6.2 in a virtual machine, installed from the official image and updated from 0.4.4 with `omarchy plugin update`. The box was opened with its key and typed into. That is the first time anything typed into a 0.4 or 0.5 box reached a real desktop. The virtual machine has no Bluetooth, no battery, no microphone and no screen to dim.

The model is still the one from 0.4.0, so an update from 0.4 downloads nothing.

## 0.4.4

Makase no longer does the opposite of what you asked, or something you never asked for.

What it plans:

- A shutdown, a restart, a logout and closing every window have to be asked for in the request. "Turn it off" planned a shutdown, "my computer is slow" a restart and "close this window" wanted to close them all. Now Makase asks what to turn off, or says what it cannot do. "Do not reboot" plans nothing.
- "Mute the microphone" mutes it. It ran a switch that also unmuted a microphone that was muted. The same goes for unmute and for the speakers. Makase looks at how it is now, and says so when it is that way already.
- On Omarchy 4.6 "always show the dock" keeps the dock in view and "turn off the dock" turns it off. Both picked the mode that hides the dock when a window opens. Undo puts back any of the four modes.
- "Stop Spotify from starting at login" used to add a line that starts it. Makase cannot take that line out yet, and now it says so and names the file.
- "Remove Bluetooth from the bar" turned Bluetooth off, and "save this look as work" switched the theme. Both are refused with the reason.
- All of "gaps 12, border 3 and rounding 8" is done. One gap for both sides is two settings and a reply holds three, so the border was dropped without a word. With "border 3, rounding 8 and gaps 12" only the inner gaps changed. Opacity had the same fault. A request like these runs the model once for each part.
- A reminder can have a time of day: "at 20:15", "at 5pm", "tonight at 8", "tomorrow at 9". The plan shows how long that is from now. A day of the week and anything more than 24 hours away still do not work.

What it does:

- `makase undo` right after an install took away the key that opens Makase. It steps over that key now, for older installs too.
- An error that was in your Hyprland config before no longer blocks every setting and keybinding. The change is made, and Makase tells you about the error, because it can keep the change from working. A new error still takes the change out.
- A command that leaves a program running no longer holds Makase up until that program ends. The night light does that when it was not running before. On an Omarchy 4.6.1 laptop 0.4.3 was still waiting after 15 seconds, when the test stopped it. 0.4.4 took half a second.
- A line in the undo history that a crash damaged costs that line and not the whole history.
- `XDG_CONFIG_HOME` and the like count as not set when they are empty.

The words are checked after the model has replied, so nothing was trained again. Of the 752 written test requests this misses 3, the same as 0.4.3. The model is the one from 0.4.0, so an update from 0.4 downloads nothing. On that laptop this version muted and unmuted the microphone and the speakers, kept the dock in view and hid it again, set gaps, border and rounding in one request, and turned on the night light. Undo put each of them back. That ran from a terminal, beside the installed 0.4.3. After the release the laptop went from 0.4.3 to 0.4.4 with `omarchy plugin update`, and `makase doctor` passes there. Nobody has typed into the text box of any 0.4 on a real desktop yet.

## 0.4.3

Fixes for what went wrong when people used it: Omarchy 4.6, requests in capitals, reminder times, a held Enter and a busy machine.

Omarchy 4.6:

- Omarchy 4.6 renamed some commands. Makase runs them under the new name where the old one is gone, and undo does the same. Written by Imacx-maria.
- It also moved 26 of the 214 menu entries and dropped 8. Asked for one it does not have, Omarchy opens nothing and reports that all went well. Makase now reads the menu file the desktop uses, opens a moved entry by its new id and says which one is missing.
- A command this Omarchy lacks is refused by name. It used to become the nearest command that was there.
- `~/.config/hypr/bindings.lua` can end in a `return`. A new line goes in front of it, where it used to go after it and break the file. Written by 金糸雀. A `return` over several lines works too.

What you type:

- A request in capitals is understood. Of 752 test requests typed that way 0.4.2 missed 151, and this misses 3.
- A typing slip is put right before the model reads it: two swapped letters, or one letter missing, too many or wrong. Of 477 test requests with such a wrong letter 0.4.2 missed 71, and this misses 11. Real words, some 8,000 of them and program names among them, and the programs on your machine are left alone.
- "Hey makase," in front of a request is left out.
- A key for a script, such as `~/bin/backup.sh`, is refused, because Makase cannot bind one. It used to bind some app instead.
- A list of four or more changes is refused with the limit of three. The fourth used to be dropped without a word.
- A key for an app the model has never heard of no longer opens a website you did not name.
- About 75 more programs that run in a terminal open in one.
- The time of a reminder is worked out from your words, not by the model. "In an hour and 15 minutes" is 75 minutes, where it was 90, and "1,5 hours" is 90 minutes. The plan says "Remind me in 1 hour 15 minutes". A time of more than 24 hours is refused, where "30 hours" was 30 minutes.
- "Volume 250" is refused with the range, where it was 25%, and so is "volume 1000", where it was 100%. The same goes for brightness, text size, and scaling steps and Wi-Fi bands that do not exist.

Enter:

- Holding Enter counts as one press. The key's repeats could ask, confirm and apply a shutdown in one go.
- No plan is applied before it has been on screen for 400 ms, and a double tap does not confirm a risky one.

Your files:

- A config file is written beside the old one and put in its place whole, so a full disk cannot leave half a file. A Lua file that no longer loads after the change is put back.
- An undo that fails halfway remembers what is left, and the next undo carries on there.
- A volume change that fails halfway puts the old volume back.
- A change that cannot be written to the undo history is taken back at once. It used to stay, with an error and no undo. A line of that history cut off by a crash no longer takes the next change with it.
- Two requests at the same moment no longer delete each other's plan.

The model file:

- The folder of the model belongs to you alone. It is closed to other users, may not be a link, and neither may the files in it. If you had linked it to another place, Makase asks for a real folder there. The checksum is worked out again whenever the file, the folder or the note beside it could have been changed by someone else. The first request after this update does that once.

Speed:

- A busy machine slows a request down far less. On an Omarchy 4.6.1 laptop, held to four CPUs with another program on one of them, four requests in a row took 0.4.2 between 1.3 and 8 seconds. They take 0.5 to 0.7 seconds now. How bad it was depends on the machine: on another one, 0.4.2 had not finished the four after 40 seconds. Makase now looks at how many CPUs are free and uses no more threads than that. A step that still takes too long is stopped and done again on one thread.
- Makase guesses the reply from your words and lets the model check several words of the guess at once. The replies are the same with and without it in 2,620 test requests. On an Apple CPU with four threads a request went from 30 to 23 ms. On GitHub's x86-64 machine it went from 52 to 45 ms. The Linux build for ARM gains 5% at most on requests like these.
- In everyday use on that laptop, with the two versions taking turns, a request in an open session went from 103 to 87 ms, and one from a terminal from 172 to 148 ms.

No request in the test files that 0.4.2 got right is wrong now. The model is the one from 0.4.0, so an update from 0.4 downloads nothing. The update ran on a real Omarchy 4.6.1 laptop, from 0.3.2 with `omarchy plugin update`. `makase doctor` passes there, and 13 test requests got the right plan or the right refusal. Nobody has typed into the text box of this version on a real desktop yet. New in the tests is one that types into the real text box with real key events.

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
