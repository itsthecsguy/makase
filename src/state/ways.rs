//! How things are done on Omarchy, for "how do I" and "which key".
//!
//! Most of it the cards and the list of keys say on their own. What people
//! call a thing and what Omarchy calls its key are often two words, as in "copy"
//! and "Universal copy". The table here joins the two. The keys themselves are
//! always read from the desktop, so one that was changed is named as it is now.

use crate::find::key_lines;

pub(super) struct Way {
    /// The words for it, with a comma between entries. All words of one entry have
    /// to be there.
    needs: &'static str,
    /// The other words it may be said with. Any other word, and it is about
    /// something else.
    with: &'static str,
    /// What is said in front of the keys. Empty for what Omarchy calls them.
    says: &'static str,
    /// What Omarchy calls the keys. The ones that are there are named. None for
    /// what is typed here.
    pub(super) keys: &'static [&'static str],
    /// The words that make it about something else, though they say nothing in
    /// other entries. An app is not restarted with the system menu.
    not: &'static str,
}

impl Way {
    pub(super) const fn not(self, not: &'static str) -> Way {
        Way { not, ..self }
    }
}

pub(super) const fn way(needs: &'static str, with: &'static str, says: &'static str, keys: &'static [&'static str]) -> Way {
    Way { needs, with, says, keys, not: "" }
}

/// Words that say nothing about what it is.
const IDLE: &str = "can could through a an the my this that these those some any to of in on at for from with by it its is are be do does did i you me we one ones and or just \
    here there again back now quickly quick fast easily actually really properly go get make use using used have new different other another currently current \
    works work happen keyboard keys key shortcut shortcuts hotkey button please thing things something stuff between around screen window windows app apps program programs \
    when want way best omarchy computer laptop machine pc system desktop your up open opens bring press hit trigger triggers";

/// The first that fits counts.
const WAYS: &[Way] = &[
    way(
        "float pin, pin window, pins window, window top, window stay, always top, picture in picture, pin app, pops window, pop out window, pop window out, keep window visible",
        "float floats pin pins stay stays top always keep keeps every all workspace workspaces pop pops out small corner over other both visible picture",
        "",
        &["Pop window out (float & pin)"],
    ),
    way(
        "scrolling screenshot, scroll screenshot, long screenshot, page screenshot, scrolled screenshot, scrolling capture, scroll capture, screenshot scrolls",
        "scroll scrolls scrolling long whole full entire page web website webpage site take taking capture longer than",
        "For a scrolling one, press S before you draw the region. The key for screenshots",
        &["Screenshot"],
    ),
    way(
        "screenshot without print, screenshot no print, screenshot missing print, screenshot don't print, screenshot isn't print, screenshot doesn't print, screenshot lacks print",
        "print printscreen prtsc prtscn button have has without no missing don't doesn't isn't lacks when if keyboard take taking",
        "",
        &["Screenshot"],
    ),
    way(
        "workspace layout, switch layout window, cycle layout, tiling layout, next layout, change layout, scrolling layout, change tiling, switch tiling, floating layout",
        "switch change cycle next layout layouts tiling scrolling floating toggle mode",
        "",
        &["Cycle workspace layout"],
    )
    .not("keyboard input language typing"),
    way("quake, quake console, drop down terminal, dropdown terminal, quick console, quick terminal", "toggle show hide drop down console terminal quick move send put", "", &["Toggle Quake console", "Move window to Quake console"]),
    way(
        "show reminders, see reminders, list reminders, view reminders, my reminders, check reminders, what reminders, upcoming reminders, active timers, see timers, show timers, list timers",
        "show see list view check what all upcoming coming active running timers reminders find",
        "",
        &["Show reminders"],
    ),
    way("save window width, remember window width, save window size, save width", "save remember size width keep", "", &["Save window width", "Restore window width"]),
    way("restore window width, restore width, saved width, saved window width, restore window size", "restore saved size width back bring", "", &["Restore window width"]),
    way(
        "window wider, widen window, expand window, grow window, enlarge window, window bigger, window larger, app wider",
        "wider widen expand grow enlarge bigger larger little bit",
        "",
        &["Expand window left"],
    ),
    way(
        "window narrower, shrink window, window smaller, narrow window, app narrower, window thinner",
        "narrower narrow shrink smaller thinner little bit",
        "",
        &["Shrink window left"],
    ),
    way("window taller, window higher", "taller higher little bit", "", &["Expand window down"]),
    way("window shorter, window lower", "shorter lower little bit", "", &["Shrink window up"]),
    way("tmux shortcut, tmux keys, shortcut tmux list, tmux shortcuts", "list see show find look what all", "", &["Tmux keybindings", "Tmux"]),
    way("herdr shortcut, herdr keys", "list see show find look what all", "", &["Herdr keybindings", "Herdr"]),
    way(
        "workspace other monitor, workspace monitor, workspace other screen, workspace second screen, workspace another screen, workspace next screen, desktop other monitor, workspace \
         external screen",
        "move moves send throw put push second external monitor screen next onto over whole entire",
        "",
        &["Move workspace to left monitor", "Move workspace to right monitor"],
    )
    .not("window app"),
    way(
        "window out group, take window group, remove window group, ungroup window, ungroup, leave group, window leave group, take out group",
        "take out remove ungroup leave move moves pull drag tab",
        "",
        &["Move active window out of group"],
    ),
    way(
        "next window group, between window group, switch window group, cycle group, switch tab group, next tab group, other window group, between tab group, flip group",
        "next switch cycle flip tab tabs move jump grouped",
        "",
        &["Next window in group", "Previous window in group"],
    ),
    way("window into group, add window group, move window group, put window group", "add into put move tab join", "", &["Toggle window grouping", "Move window to group on left"]),
    way("show time, see time, what time, shows time, tell time, see clock, show clock", "show shows see tell what check clock without bar", "", &["Show time"]),
    way("world clock, time zones, other time zones, time cities, world time", "world clock show see cities time zones", "", &["World clock"]),
    way("webcam bigger, webcam larger, camera bigger, enlarge webcam, grow webcam, webcam size, resize webcam, overlay bigger", "overlay picture bigger larger size resize enlarge grow webcam camera recording during while", "", &["Make webcam overlay larger", "Make webcam overlay smaller"]),
    way("webcam smaller, camera smaller, shrink webcam, overlay smaller", "overlay picture smaller shrink webcam camera recording during while", "", &["Make webcam overlay smaller"]),
    way(
        "former workspace, last workspace, previous workspace was, workspace came, workspace before, back workspace, last desktop",
        "former last previous before was came go jump return switch where",
        "",
        &["Former workspace"],
    ),
    way(
        "focus next monitor, focus other monitor, focus other screen, focus monitor, focus second monitor, switch monitor, jump other monitor, cursor other monitor, next monitor, move focus monitor, switch screen, other monitor, focus second screen",
        "focus switch jump cursor move second keyboard next external between",
        "",
        &["Focus on next monitor"],
    )
    .not("window app workspace input hdmi off"),
    way("full width, window whole width, maximize window, maximize, window fill width", "whole width fill toggle maximize", "", &["Full width"]),
    way("private browser, private window, incognito, private browsing, incognito window, private tab, browser privately", "browser browsing private mode tab web", "", &["Browser (private)"]),
    way("transcode, convert video, compress video, shrink video, convert picture, convert image, video smaller", "compress smaller file video picture image photo format another", "", &["Transcode"]),
    way("share file, share files, send file phone, localsend, share menu, send file computer, share something", "send phone file files folder clipboard menu another nearby", "", &["Share"]),
    way("password manager, passwords, 1password, my passwords", "manager show see", "", &["Passwords"]).not("wifi change"),
    way(
        "monitor scaling, screen scaling, scale screen, everything bigger, scaling up, scaling down, ui bigger, scale monitor, all bigger screen, change scaling, interface bigger",
        "scale scaling bigger smaller larger up down change interface ui text",
        "",
        &["Monitor scaling up", "Monitor scaling down"],
    )
    .not("window font terminal webcam"),
    way("window transparent, window see through, window transparency, toggle transparency, window opaque", "toggle transparent transparency see opaque opacity turn off", "", &["Toggle transparency on a window"]),
    way("laptop screen off, turn laptop screen, laptop display off, disable laptop screen, built-in screen off, only external monitor, laptop screen", "turn off on disable enable built-in only external toggle close", "", &["Toggle laptop display"])
        .not("mirror brightness"),
    way("open last notification, act notification, open notification, click notification, invoke notification, answer notification, go notification", "last latest newest click act invoke respond answer keyboard", "", &["Dismiss, invoke, or focus last notification"]),
    way("control notifications, notifications keyboard, navigate notifications, notifications without mouse", "control navigate without mouse select", "", &["Control notifications with the keyboard"]),
    way("record without audio, record no audio, record without sound, screen recording without sound, screen recording no sound, record silent, recording without audio, recording no sound", "record recording without no audio sound silent video microphone", "", &["Screenrecording with no audio"]),
    way("open makase, summon makase, this box, makase, text box", "summon box show get called", "", &["Makase"]),
    way(
        "compose key, type accents, type special characters, accented letters, accents, umlauts, special characters, type umlaut, type accent, accented characters, foreign letters",
        "type write enter insert special accented foreign letter letters character characters compose",
        "Hold Shift and press Caps Lock, which is the compose key, then the two parts of the letter, such as ' and e.",
        &[],
    ),
    way("next track, next song, skip song, skip track, next tune", "skip play music go", "", &["Next track"]),
    way("previous track, previous song, last song, go back song, song before", "previous last before play music go back", "", &["Previous track"]),
    way("pause music, play pause, pause song, stop music, resume music, play music, pause play", "pause play stop resume song video media", "", &["Play"]),
    way(
        "switch audio, switch speakers, switch sound output, change audio output, change sound output, audio output, sound output, switch headphones, cycle audio",
        "switch change cycle output device headphones speakers sound audio toggle next",
        "",
        &["Switch audio output"],
    ),
    way("hide bar, show bar, top bar, bring back bar, toggle bar, hide top bar", "hide show toggle bring top menu status gone", "", &["Toggle top bar"]).not("dock background"),
    way("window gaps, toggle gaps, remove gaps, gaps", "toggle remove turn off on space between", "", &["Toggle window gaps"]),
    way("close notification, clear notifications, dismiss all notifications, clear all notifications", "all clear dismiss close once", "", &["Dismiss all notifications"]),
    way("monitor settings, display settings, monitor setting, resolution setting, display resolution, screen resolution, set resolution, set refresh rate, change refresh rate, monitor panel, display panel, refresh rate setting, arrange monitors", "settings setting panel resolution refresh rate arrange change set", "", &["Display"]),
    way("sound settings, audio settings, sound setting, audio panel, sound panel, volume settings, microphone settings, speaker settings", "settings setting panel volume mic microphone speaker", "", &["Audio"]),
    way("network settings, wifi settings, internet settings, network panel, wifi panel, wifi setting", "settings setting panel", "", &["Network"]),
    way("bluetooth settings, bluetooth panel, bluetooth menu, pair bluetooth, connect bluetooth, pair headphones, pair device, connect headphones", "settings setting panel pair connect headphones speaker mouse keyboard controller device devices menu add", "", &["Bluetooth"]),
    way("power settings, battery settings, power panel, battery panel, power profile, power mode, power saver", "settings setting panel profile mode saver change switch", "", &["Power"]),
    way("weather panel, see weather, show weather, weather", "panel show see check forecast", "", &["Toggle weather"]),
    way("lock, locks", "screen leave before locked", "Lock the screen", &["Lock system"]).not("app window keyboard"),
    way("copy paste", "text words selected selection", "", &["Universal copy", "Universal paste"]),
    way("copy", "text words selected selection copies terminal console line lines link url address paragraph sentence", "", &["Universal copy"]),
    way("copies", "text words selected selection", "", &["Universal copy"]),
    way("paste, pastes", "text words copied terminal console link url", "", &["Universal paste"]),
    way("cut, cuts", "text words selected selection", "", &["Universal cut"]),
    way("select all, select everything, selects all, selects everything", "text", "", &["Select all"]),
    way(
        "copy text screen, copy text image, copy text picture, copy text photo, grab text, ocr, extract text, read text",
        "copy image picture photo screenshot video",
        "",
        &["Extract text (OCR) from screenshot"],
    ),
    way(
        "leave full screen, exit full screen, out full screen, quit full screen, stop full screen, end full screen",
        "mode full fullscreen video game",
        "The same key goes in and out",
        &["Full screen"],
    ),
    way(
        "full screen, fullscreen, fill screen, whole screen, entire screen, fills screen",
        "fullscreen mode video enter turn put take cover game view toggle toggles switch makes goes",
        "",
        &["Full screen"],
    ),
    way(
        "alt tab, to another window, to different window, between window, between app, to another app, switch windows, switch window, switch apps, switch app, switch \
         programs, switch program, change windows, change app, cycle windows, next window, to other window, switches windows, switches apps, toggle windows, toggle apps, \
         cycle apps, cycles windows, flip windows",
        "focus cursor",
        "",
        &["Focus on next window", "Focus on previous window"],
    ),
    way(
        "move between window, move between app, jump between window, jump between app, hop between window, jump next window, jump other window",
        "focus cursor move jump hop",
        "",
        &["Focus on next window", "Focus on previous window"],
    ),
    way(
        "split screen, side by side, next each other, windows same time, tile windows, snap windows, snap window, split window, half screen, two windows once, \
         splitscreen, split windows, windows beside, windows both visible",
        "two 2 three sit stand share beside both visible other put tile half halves each sides split view see show left right fit arrange have set place next time once same",
        "Windows on one workspace share the screen by themselves. To turn the way they are split",
        &["Toggle window split"],
    ),
    way(
        "swap windows, swap window, swap places, swap sides, rearrange windows, swap two, switch places, reorder windows, swaps windows",
        "two 2 places sides positions",
        "",
        &["Swap window to the left", "Swap window to the right"],
    ),
    way(
        "window other screen, window other monitor, window other display, window second screen, window second monitor, window external monitor, window another \
         monitor, window another screen, window next monitor, window between monitors, windows between monitors, window different monitor, windows other \
         monitor, windows between screens, window to monitor, app other monitor, app other screen",
        "move moves send throw put drag shift push second external monitor monitors screens display displays next over onto",
        "",
        &["Move window to left monitor", "Move window to right monitor"],
    ),
    way(
        "window workspace, window desktop, app workspace, window virtual desktop, windows workspaces, window workspaces, app desktop",
        "move moves send throw put drag shift push switch virtual workspace workspaces desktops onto over next",
        "",
        &["Move window to workspace 1"],
    ),
    way(
        "switch workspaces, switch workspace, change workspace, change workspaces, next workspace, switch desktops, switch desktop, change desktops, virtual \
         desktops, other workspace, another workspace, different workspace, between workspaces, between desktops, multiple desktops, switches workspaces, \
         another desktop, switches workspace, other desktop, next desktop, different desktop, previous workspace",
        "previous switch change move jump virtual desktop desktops workspace workspaces multiple next",
        "",
        &["Switch to workspace 1", "Next workspace"],
    ),
    way("scratchpad", "toggle see show use send hide opens", "", &["Toggle scratchpad", "Move window to scratchpad"]),
    way(
        "minimize, minimise, minimizes, minimises, hide window, hides window, hide app",
        "away dock hide hides taskbar",
        "",
        &["Minimize window to the dock"],
    ),
    way(
        "close all window, close all app, close all",
        "application active focused close once",
        "",
        &["Close all windows"],
    ),
    way(
        "close window, close windows, close app, close apps, close program, quit app, quit program, exit app, exit program, quit application, close \
         application, closes window, window go away, window disappear, window gone, rid window, rid app, shut window, close something, close this, closes app, closes apps, closes windows",
        "hang hangs hanging frozen freezes stuck crashed responding respond not isn't doesn't won't application active focused exit quit away disappear gone rid shut",
        "",
        &["Close window"],
    ),
    way(
        "float window, floating window, window float, windows float, float windows, window floating, pop window, floats window, floating windows, untile \
         window, stop tiling",
        "float floating free mode toggle toggles turn let tiled tiling out freely",
        "",
        &["Toggle window floating/tiling"],
    ),
    way(
        "restart computer, restart laptop, restart pc, restart machine, restart system, restart, reboot, restarts, reboots",
        "safely whole",
        "Restart is in the system menu",
        &["System menu"],
    )
    .not("app window screen keyboard"),
    way(
        "shut down, shutdown, power off, turn thing off, turn off computer, turn off laptop, turn off pc, turn off machine, turn computer off, turn laptop off, \
         switch off computer, switch off laptop, turn pc off, switch computer off, switch laptop off, power down, turn off system, shuts down, turns off \
         computer, switch off pc",
        "safely down off night",
        "Shut down is in the system menu",
        &["System menu"],
    )
    .not("app window screen keyboard"),
    way(
        "log out, logout, sign out, log off, logoff, sign off, switch user, switch users, logs out",
        "user account session change",
        "Log out is in the system menu",
        &["System menu"],
    )
    .not("app window"),
    way("power menu, system menu", "see show find", "", &["System menu"]),
    way("start menu, main menu, omarchy menu, menu", "see show find start main where", "", &["Omarchy menu"]),
    way(
        "app launcher, launcher, all apps, open app, open apps, open program, open programs, launch app, launch apps, launch program, start app, start program, \
         run program, run app, app list, list apps, find apps, see apps, installed apps, open application, launch application, app menu, apps menu, find app, \
         applications, start apps, launches apps, start programs",
        "launch start run find see list search installed application applications menu show where launcher",
        "",
        &["Apps"],
    ),
    way(
        "keyboard shortcuts, key shortcuts, shortcuts, hotkeys, keybindings, keybinds, cheat sheet, cheatsheet, key bindings, list keys",
        "see show find look list learn view know what where bindings keybindings hotkeys sheet all every full",
        "",
        &["Keybindings"],
    )
    .not("new own make"),
    way(
        "remove shortcut, unbind shortcut, disable shortcut, unbind key, clear shortcut, remove key, turn off shortcut",
        "remove unbind disable clear free turn off",
        "Type the keys, such as: unbind super+f9",
        &[],
    ),
    way(
        "record screen, screen recording, record video, screen record, record desktop, screencast, screenrecord, records screen, screen recorder, capture video",
        "record recording video take start stop capture part area whole gif starts stops",
        "",
        &["Screenrecording"],
    ),
    way(
        "screenshot, screenshots, screen shot, print screen, capture screen, screen capture, screengrab, screen grab, picture screen, photo screen, snapshot \
         screen, printscreen, snip, screencap, snipping, screen shots",
        "take takes taking capture captures grab part area region piece section window whole entire full single only screenshot shot picture photo snip tool \
         selection crop selected specific",
        "",
        &["Screenshot"],
    ),
    way(
        "color picker, colour picker, pick color, pick colour, copy color, color pixel, colour pixel, hex color, hex colour, color code, get color, get colour",
        "pick copy code hex pixel color colour find",
        "",
        &["Color picker"],
    ),
    way(
        "emoji, emojis, smiley, smileys, emoticon",
        "face type insert write add enter picker find send see search",
        "",
        &["Emojis"],
    ),
    way(
        "clipboard, copied before, copied earlier, things copied, paste history",
        "history manager see show look find view copied before earlier old older last access paste previous",
        "",
        &["Clipboard manager"],
    ),
    way(
        "switch keyboard language, switch keyboard layout, change keyboard language, change keyboard layout, switch input language, change input language, type \
         another language, type different language, switch languages, switch language, switch layouts, other keyboard layout, another keyboard language, switch \
         keyboard, switch keyboards",
        "change type switch keyboard language languages layout layouts input typing",
        "",
        &["Switch input language"],
    ),
    way(
        "zoom, magnify, magnifier, magnifying glass, magnifying, zoom in, zoom out, zooms in, zooms",
        "reset out part glass like see all bigger big everything",
        "",
        &["Zoom in", "Reset zoom"],
    ),
    way(
        "dictate, dictation, voice typing, type voice, speech text, talk type, type talking, type speaking, voice input",
        "start toggle voice turn speech typing text instead",
        "",
        &["Toggle dictation", "Start dictation (push-to-talk)"],
    ),
    way(
        "task manager, activity monitor, what is running, processes, kill process, running programs, running apps, cpu usage, using memory, using cpu, resource \
         usage",
        "see show find view kill end what running usage memory cpu check manager process monitor much",
        "",
        &["Activity"],
    ),
    way(
        "my files, see files, file explorer, file manager, find file, find files, search file, browse files, file browser, files, look files, explorer, find folder, see \
         folders, find documents",
        "see find browse look search file files folder folders document documents explorer where show view manager",
        "",
        &["File manager"],
    )
    .not("different another change backup back"),
    way(
        "command line, terminal, console, shell, command prompt",
        "start launch launches emulator line find second two command",
        "",
        &["Terminal"],
    )
    .not("different change"),
    way(
        "change theme, switch theme, change themes, switch themes, pick theme, choose theme, set theme, select theme, change colors, change colours, change \
         color scheme, theme picker, theme menu, changes theme",
        "colors colours scheme color theme pick choose select look",
        "",
        &["Theme menu"],
    ),
    way(
        "change wallpaper, change background, switch wallpaper, set wallpaper, set background, pick wallpaper, choose wallpaper, choose background, change \
         desktop picture, different wallpaper, new wallpaper, switch background, changes wallpaper, changes background, next wallpaper, change wallpapers, \
         change backgrounds, wallpaper picker, change desktop background, change picture background",
        "change switch set pick choose picture wallpaper background image select behind",
        "",
        &["Background switcher"],
    ),
    way(
        "notification history, old notifications, missed notifications, past notifications, notifications missed, see notifications, previous notifications, \
         earlier notifications, last notifications",
        "see show find view notifications history check look list where old missed last",
        "",
        &["Open notification history"],
    ),
    way(
        "mirror screen, mirror display, duplicate screen, mirror laptop, same both screens, mirror screens, clone screen, mirror monitor",
        "external monitor display displays projector tv second screens both same show picture onto duplicate",
        "",
        &["Toggle laptop display mirroring"],
    ),
    way(
        "resize window, resize windows, change size window, change window size, resizes window",
        "size change mouse active",
        "",
        &["Resize window"],
    ),
    way(
        "install app, install apps, install program, install programs, install software, install package, install something, download app, download apps, get \
         apps, install application, install applications, app store",
        "install download add package software application applications where store",
        "Install is in the Omarchy menu",
        &["Omarchy menu"],
    ),
    way(
        "uninstall app, uninstall apps, uninstall program, uninstall something, uninstall package, remove app, remove apps, remove program, delete app, delete \
         apps, delete program, uninstall application, uninstall software, uninstall programs, remove software, remove package",
        "uninstall remove delete package software application applications",
        "Remove is in the Omarchy menu",
        &["Omarchy menu"],
    ),
    way(
        "free up space, free space, more space, make space, clear space, save space, clean up disk, more storage, free up storage",
        "free up more make clear save clean some disk drive storage space hard",
        "To remove apps you do not need, open the Omarchy menu",
        &["Omarchy menu"],
    )
    .not("window desktop workspace screen"),
    way(
        "dark mode, dark theme, light mode, light theme, dark look, light look",
        "turn on enable switch change activate enter off disable set theme mode",
        "Dark and light themes are in the theme menu",
        &["Theme menu"],
    ),
    way(
        "add keybinding, add shortcut, add hotkey, create shortcut, create keybinding, make shortcut, set shortcut, bind key, add keybind, set hotkey, custom \
         shortcut, new keybinding, new shortcut, custom keybinding, assign key, make hotkey, create hotkey, assign shortcut, own shortcut, own shortcuts, \
         custom shortcuts, set keybinding",
        "add create set bind assign custom own",
        "Type the keys and what they open, such as: super+f9 opens youtube",
        &[],
    ),
    way(
        "wifi, connect internet, get online, connect network, on internet, join network, go online, change network, switch network",
        "connect join get on network networks internet online new add find see choose pick wireless change switch list available different another",
        "",
        &["Network"],
    ),
    way(
        "stop notifications, turn off notifications, silence notifications, mute notifications, disable notifications, hide notifications, block notifications, \
         pause notifications, do not disturb, turn notifications off",
        "popping popups up off turn for while showing appearing coming mode not disturb enable",
        "",
        &["Toggle silencing notifications"],
    ),
    way(
        "undo, undo change, take back, revert, revert change, undo last",
        "last change changes did made what take",
        "Type undo. That takes back the last change Makase made",
        &[],
    )
    .not("app window"),
    way(
        "unminimize, unminimise, bring back minimize, restore minimize, get back minimize, minimized window, minimised window, restore window, bring back window, see minimize",
        "restore bring minimized minimised hidden unminimize unminimise see find show reopen",
        "Type: bring back the minimized window",
        &[],
    ),
    way("group window, group windows", "together tab tabs", "", &["Toggle window grouping"]),
    way(
        "drag window, move window around, move window mouse, move window freely, drag window around",
        "move drag mouse freely",
        "",
        &["Move window"],
    ),
    way(
        "settings, preferences, control panel, system settings, settings menu",
        "find where see change menu control panel preferences settings into show",
        "Settings are in the Omarchy menu, under Setup",
        &["Omarchy menu"],
    ),
    way(
        "search web, search internet, search online, google something, google, look up something, search google, web search, search something",
        "search web internet online google look up box",
        "Type what to look for, such as: search for pasta recipes",
        &[],
    ),
    way(
        "change volume, adjust volume, control volume, turn volume, volume up, volume down, raise volume, lower volume, increase volume, decrease volume, volume keys, change sound, turn sound up, turn sound down, louder, quieter, more sound, more volume, less sound, less volume",
        "more less softer music change adjust control turn raise lower increase decrease up down higher louder quieter sound volume set",
        "The volume keys do that. Or type how loud, such as: volume 40",
        &[],
    ),
    way(
        "change brightness, adjust brightness, control brightness, turn brightness, brightness up, brightness down, raise brightness, lower brightness, increase brightness, decrease brightness, brightness keys, screen brighter, screen dimmer, screen darker, more light screen, less light screen, screen less bright, screen more bright",
        "more less bright brighter dimmer darker light change adjust control turn raise lower increase decrease up down higher set level",
        "The brightness keys do that. Or type how bright, such as: brightness 40",
        &[],
    ),
    way(
        "remove notification, dismiss notification, close notification, rid notification, clear notification, dismiss popup, remove popup, close popup",
        "rid notifications clear dismiss popup popups old last single all",
        "",
        &["Dismiss last notification", "Dismiss all notifications"],
    ),
    way(
        "check battery, see battery, battery level, battery percentage, battery life, battery left",
        "check see show view find look level percentage life left remaining status much charge",
        "",
        &["Show battery remaining"],
    ),
    way(
        "do math, do maths, do sums, calculate, calculator, add numbers, math, maths",
        "numbers sums math maths calculate calculations something find",
        "",
        &["Calculator"],
    ),
    way(
        "stop timer, cancel timer, close timer, clear timer, remove timer, delete timer, stop alarm, cancel alarm, clear alarm, remove alarm, delete alarm, \
         cancel reminder, clear reminder, remove reminder, delete reminder, stop reminder",
        "stop cancel close clear remove delete timer alarm reminder running turn off",
        "To stop one of them, type its name, such as: cancel the tea timer. To stop all of them, type: cancel the reminders. The key for it",
        &["Clear reminders"],
    ),
    way(
        "set timer, set alarm, start timer, set reminder, make reminder, create reminder, add reminder, new reminder, timer, get reminder",
        "set start make create add reminder alarm timer for minutes",
        "Type it, such as: remind me in 10 minutes to stretch. The key for it",
        &["Set reminder"],
    ),
];

/// Words that are one and the same here. The table is read through it too.
const SAME: &[(&str, &str)] = &[
    ("application applications apps program programs software package packages", "app"),
    ("exit exits quit quits closes end ends", "close"),
    ("start starts launch launches run runs opens", "open"),
    ("windows", "window"),
    ("workspaces", "workspace"),
    ("desktops desk desks", "desktop"),
    ("screens", "screen"),
    ("monitors display displays", "monitor"),
    ("wallpapers background backgrounds", "wallpaper"),
    ("themes", "theme"),
    ("shortcuts hotkey hotkeys keybinding keybindings keybind keybinds", "shortcut"),
    ("switches", "switch"),
    ("focuses", "focus"),
    ("changes", "change"),
    ("uninstall uninstalls delete deletes removes", "remove"),
    ("download", "install"),
    ("takes", "take"),
    ("colour", "color"),
    ("colours", "colors"),
    ("minimise minimizes minimises", "minimize"),
    ("everything", "all"),
    ("stuff", "something"),
    ("notification notifs", "notifications"),
    ("folders", "folder"),
    ("screenshots", "screenshot"),
    ("emojis smiley smileys emoticon", "emoji"),
];

fn same(word: &str) -> &str {
    SAME.iter().find(|(words, _)| words.split(' ').any(|one| one == word)).map_or(word, |(_, one)| one)
}

/// True if all words of an entry are there.
fn has_all(said: &[String], entry: &str) -> bool {
    entry.split(' ').all(|word| said.iter().any(|one| one == same(word)))
}

fn find(what: &str) -> Option<&'static Way> {
    find_in(WAYS, "", what)
}

/// The number somebody named for a key that comes with one, as in "workspace 5".
fn number(what: &str) -> Option<u8> {
    let mut all = what.split(' ').filter_map(|word| word.parse().ok()).filter(|number| (1..=10).contains(number));
    all.next().filter(|_| all.next().is_none())
}

/// The first of a table that fits, with more words that say nothing in it.
pub(super) fn find_in(table: &'static [Way], idle: &str, what: &str) -> Option<&'static Way> {
    let what = what
        .replace("fullscreen", "full screen")
        .replace("shutdown", "shut down")
        .replace("logout", "log out")
        .replace("wi-fi", "wifi");
    // That one is no keyboard, and "lock the keyboard" is about one.
    let what = what.replace("keyboard shortcut", "shortcut").replace("keyboard key", "key");
    let numbered = number(&what).map(|number| number.to_string());
    let said: Vec<String> = what
        .split([' ', '/', ',', '-'])
        .filter(|word| !word.is_empty())
        .map(|word| same(word).to_string())
        .collect();
    let in_list = |list: &str, word: &str| list.split_whitespace().any(|one| same(one) == word);
    let fits = |way: &&Way| {
        if said.iter().any(|word| in_list(way.not, word)) {
            return false;
        }
        let named = |word: &str| way.needs.split(", ").any(|entry| has_all(&said, entry) && in_list(entry, word));
        let counts = |word: &str| numbered.as_deref() == Some(word) && way.keys.iter().any(|key| key.ends_with(" 1"));
        way.needs.split(", ").any(|entry| has_all(&said, entry))
            && said
                .iter()
                .all(|word| in_list(IDLE, word) || in_list(idle, word) || in_list(way.with, word) || named(word) || counts(word))
    };
    table.iter().find(fits)
}

/// Whether the table has it, whatever its keys are.
pub fn has(what: &str) -> bool {
    find(what).is_some()
}

/// The keys of an entry of the table, as they are bound now.
pub fn known(what: &str, listing: &str) -> Option<String> {
    let way = find(what)?;
    if way.keys.is_empty() {
        return Some(format!("{}.", way.says));
    }
    let keys = |does: &str| {
        let mut all: Vec<&str> = key_lines(listing).filter(|(_, named)| *named == does).map(|(keys, _)| keys).collect();
        // A media key is only worth a word when there is no other.
        if all.iter().any(|keys| !keys.contains("XF86")) {
            all.retain(|keys| !keys.contains("XF86"));
        }
        all.truncate(2);
        (!all.is_empty()).then(|| in_words(&all.join(" or ").replace(" / ", " or ")))
    };
    let lines: Vec<String> = way
        .keys
        .iter()
        .filter_map(|does| {
            // "Workspace 5" has a key of its own.
            let one = does.strip_suffix(" 1").zip(number(what)).map(|(does, number)| format!("{does} {number}"));
            let more = if one.is_none() && does.ends_with(" 1") { ", and so on" } else { "" };
            let does = one.as_deref().unwrap_or(does);
            let says = if way.says.is_empty() { does } else { way.says };
            Some(format!("{says}: {}{more}", keys(does)?))
        })
        .collect();
    (!lines.is_empty()).then(|| lines.join(". "))
}

/// The keys with a picture on them by what people call them. "XF86AudioNext" says
/// nothing to who looks for it.
pub fn in_words(keys: &str) -> String {
    const NAMES: &[(&str, &str)] = &[
        ("XF86AudioRaiseVolume", "the volume up key"),
        ("XF86AudioLowerVolume", "the volume down key"),
        ("XF86AudioMicMute", "the microphone key"),
        ("XF86AudioMute", "the mute key"),
        ("XF86AudioNext", "the next track key"),
        ("XF86AudioPrev", "the previous track key"),
        ("XF86AudioPlay", "the play key"),
        ("XF86AudioPause", "the pause key"),
        ("XF86MonBrightnessUp", "the brightness up key"),
        ("XF86MonBrightnessDown", "the brightness down key"),
        ("XF86KbdBrightnessUp", "the keyboard light up key"),
        ("XF86KbdBrightnessDown", "the keyboard light down key"),
        ("XF86KbdLightOnOff", "the keyboard light key"),
        ("XF86TouchpadToggle", "the touchpad key"),
        ("XF86Calculator", "the calculator key"),
        ("XF86PowerOff", "the power key"),
        ("XF86Eject", "the eject key"),
        ("XF86Display", "the display key"),
        ("mouse_down", "the mouse wheel down"),
        ("mouse_up", "the mouse wheel up"),
        ("BRACKETLEFT", "["),
        ("BRACKETRIGHT", "]"),
    ];
    NAMES.iter().fold(keys.to_string(), |keys, (name, says)| keys.replace(name, says))
}

/// The verbs of the table, for "the key for splitting windows".
const VERBS: &str = "split close lock copy paste switch take record open move swap resize mute zoom minimize maximize pause play skip change make put float show hide restart \
    search find group drag cut undo dictate type see use turn clear set start stop pick";

/// "Locks the screen" and "locking the screen" as the order it is, for a card. `None`
/// if the first word is no such verb.
pub fn as_order(what: &str) -> Option<String> {
    let (verb, rest) = what.split_once(' ')?;
    if let Some(stem) = verb.strip_suffix("ing") {
        // "Closing" lost an e, and "splitting" has one letter twice.
        let is_it = |known: &&str| {
            *known == stem || known.strip_suffix('e') == Some(stem) || stem.len() == known.len() + 1 && stem.starts_with(known) && stem.ends_with(&known[known.len() - 1..])
        };
        return VERBS.split_whitespace().find(is_it).map(|verb| format!("{verb} {rest}"));
    }
    let verb = match verb {
        "switches" | "launches" | "pushes" | "searches" => verb.strip_suffix("es")?,
        _ if verb.ends_with("ss") || verb.len() < 4 => return None,
        _ => verb.strip_suffix('s')?,
    };
    Some(format!("{verb} {rest}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYS: &str = include_str!("../../tests/fixtures/keys-4.6.2.txt");

    #[test]
    fn what_people_call_a_thing_finds_its_key() {
        for (what, line) in [
            ("copy and paste", "Universal copy: SUPER + C. Universal paste: SUPER + V"),
            ("keyboard shortcut to lock the screen", "Lock the screen: SUPER CTRL + L"),
            ("lock the screen", "Lock the screen: SUPER CTRL + L"),
            ("paste", "Universal paste: SUPER + V"),
            ("make a window full screen", "Full screen: SUPER + F"),
            ("get out of full screen", "The same key goes in and out: SUPER + F"),
            ("switch between windows", "Focus on next window: ALT + TAB. Focus on previous window: SHIFT ALT + TAB"),
            ("turn off the computer", "Shut down is in the system menu: SUPER + ESCAPE"),
            ("free up some disk space", "To remove apps you do not need, open the Omarchy menu: SUPER + SPACE"),
            ("uninstall a program", "Remove is in the Omarchy menu: SUPER + SPACE"),
            ("undo that", "Type undo. That takes back the last change Makase made."),
            ("close everything", "Close all windows: CTRL ALT + DELETE"),
            ("set a timer", "Type it, such as: remind me in 10 minutes to stretch. The key for it: SUPER CTRL + R"),
            ("search the web from here", "Type what to look for, such as: search for pasta recipes."),
            ("change the volume", "The volume keys do that. Or type how loud, such as: volume 40."),
            ("restart", "Restart is in the system menu: SUPER + ESCAPE"),
            ("open the start menu", "Omarchy menu: SUPER + SPACE"),
            ("make a new keybinding", "Type the keys and what they open, such as: super+f9 opens youtube."),
            ("remove a keybinding", "Type the keys, such as: unbind super+f9."),
            ("see all shortcuts", "Keybindings: SUPER + K"),
            ("open an app", "Apps: SUPER ALT + SPACE"),
            ("find a file", "File manager: SUPER SHIFT + F"),
            ("record my screen", "Screenrecording: ALT + PRINT"),
            ("switch to another keyboard language", "Switch input language: SUPER + I"),
            (
                "send this window to the other monitor",
                "Move window to left monitor: SUPER SHIFT CTRL + LEFT. Move window to right monitor: SUPER SHIFT CTRL + RIGHT",
            ),
        ] {
            assert_eq!(known(what, KEYS).as_deref(), Some(line), "{what}");
        }
    }

    #[test]
    fn a_word_too_many_is_about_something_else() {
        for what in [
            "copy a file to a usb stick",
            "restart the wifi",
            "shut down in an hour",
            "turn off the wifi",
            "change the theme of firefox",
            "add a keybinding to the list of firefox",
            "install firefox",
            "undo the last commit",
            "paste without formatting",
            "turn off the screen",
            "delete files",
            "open firefox",
            "turn off notifications of slack",
            "put the computer to sleep",
            "restart an app",
            "log out of this app",
            "shut down a program",
            "power off the screen",
            "lock the keyboard",
            "undo in this app",
            "open another window",
            "get a different terminal",
            "close a tab",
        ] {
            assert_eq!(known(what, KEYS), None, "{what}");
        }
    }

    #[test]
    fn a_key_that_is_gone_is_not_named() {
        assert_eq!(known("copy and paste", "SUPER + V → Universal paste").as_deref(), Some("Universal paste: SUPER + V"));
        assert_eq!(known("copy", "SUPER + V → Universal paste"), None);
    }

    #[test]
    fn what_a_key_does_is_an_order_too() {
        for (what, order) in [
            ("locks the screen", Some("lock the screen")),
            ("switches themes", Some("switch themes")),
            ("splitting windows", Some("split windows")),
            ("closing a window", Some("close a window")),
            ("muting the mic", Some("mute the mic")),
            ("string theory", None),
            ("the bar", None),
            ("sound", None),
            ("dismiss it", None),
        ] {
            assert_eq!(as_order(what).as_deref(), order, "{what}");
        }
    }
}
