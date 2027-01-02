# Security

Makase changes your desktop from typed text. It can change settings, open apps and sites, and move or close windows. A way to make it do something the plan did not show, or something it is not allowed to do, is a security bug.

Report one privately through [GitHub's vulnerability reporting](https://github.com/itsthecsguy/makase/security/advisories/new). Please do not open a public issue for it. Include the request you typed, the plan Makase printed and the output of `makase doctor`.

## What Makase may do

- Run the commands and change the settings in `makase policy`, with arguments that pass its checks.
- Do what is in `makase cards`: change, move and close windows, go to workspaces and screens, open installed apps, web addresses, folders and a web search, work the music player, turn Wi-Fi, Bluetooth, the screen and a charge limit on or off, disconnect a VPN and start dictation.
- Change the size, the rate and the turn of the screen, the size of the cursor and the sound output. A change of the screen starts one systemd user timer, `makase-screen`, which puts the old values back after 15 seconds unless you keep it.
- Set the systemd user timers `makase-quiet`, which ends do not disturb, and `makase-shutdown`. Undo or "don't shut down" stops a shutdown until it happens.
- Empty the trash. Nothing brings back what was in it, or what was not saved before a shutdown, so both take two presses of Enter.
- Ask wttr.in for the weather through Omarchy's own command, after you press Enter. Without a place in Omarchy's settings that command also asks geo.omarchy.org where the computer is.
- Look for updates with `omarchy-update-available`, after you press Enter. It asks the servers of Arch and Omarchy.
- Stop or move one of your Omarchy reminders, by its systemd user timer. Undo sets it again.
- Read the disk, the memory, the processor and its heat, the graphics chip, the address, the Wi-Fi network, Bluetooth devices, the open windows with their titles and the settings of the desktop, to answer a question. The answer is on screen and in no file.
- Show the Wi-Fi password and the last notification, after you press Enter. They go with the next key or when the box closes. In a terminal, `makase ask` prints them, and there they stay.
- Run a key or a menu entry of your own desktop, once you have picked its row and seen its plan. A command Makase does not know takes two presses of Enter with the whole command on screen. Hyprland or Omarchy runs it as your config has it, and that can go through a shell.

It does these things after you press Enter. An Enter you press up to one second before the plan is there counts only for a plan that is clear and that undo can reverse or that loses nothing.

## Worth reporting

- A plan for a command, a setting, a keybinding target or an action that is not in the list above.
- A change that is not the one the plan showed, or one that runs without Enter.
- A change that ends something, cuts a connection or loses something for good, and ran on a single Enter.
- A plan that runs a key or a menu entry nobody picked from a row, or one whose command changed after it was shown.
- A way to get text from a request, a window title, an app's name or a web page into a shell, a Lua file or a config file unescaped.
- A window title or an app's name that changes what a request does in a way the plan does not show.
- A request that is written to disk while the list of failed requests is off, or anything that sends requests or that list somewhere. A web search you asked for goes to your browser, and that is meant. So is the question to wttr.in and geo.omarchy.org when you ask for the weather. It has no word of your request in it.
- The Wi-Fi password or the text of a notification in any file of Makase, or on screen without Enter.
- A model download that passes without matching the pinned SHA-256.

A request that picks the wrong allowed action is a miss. Open a normal issue for those.
