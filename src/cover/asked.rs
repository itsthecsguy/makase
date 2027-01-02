//! Whether the words of a request ask for what a plan of the model's does.
//!
//! The model writes the nearest thing it knows and can be sure of it. "Play the
//! sound through the hdmi" muted the sound, and "24 hour clock with seconds"
//! left the seconds out. So a plan has to be earned here, word by word. Some
//! word has to name its thing and some word its way, and every word has to be
//! for something: for the plan, or for the sentence around it. One that is for
//! neither makes the plan a guess.
//!
//! The lists are the words that may be passed over. A word that is missing here
//! costs a needless warning. A word that should not be here lets a wrong plan
//! through, so words for a place, an amount or a part of a thing stand only
//! with the commands that do something about them.

use super::*;
use crate::bind;

/// What holds a sentence together, and the verbs that say no more than "do it".
const SMALL: &str = "a an the to of in on at for with and or by from as into onto through via than then also so but because since is am are was were be been being it its them they their \
     this that these those there here i im ive id me my mine myself you your u we us our can could would will should shall may might must do does did done doing have has had having if \
     what which how who please pls plz thanks thx thank hey hi hello ok okay yo makase omarchy now just really simply actually maybe kindly possible \
     make makes making made set sets setting turn turned turning switch switched switching put change changed changing give gives get gets got getting let lets use using used want wants wanted need needs \
     needed like liked prefer pick choose select see look looks looking seem seems feel feels think try go goes going come comes take bring keep keeps kept leave adjust tweak configure apply start run mode toggle option feature function thing things stuff way";

/// The computer itself is where all of this happens: "louder on this laptop".
const PLACE: &str = "computer laptop mac macbook pc machine system notebook screen display monitor";

/// How much, and how somebody feels about it.
const AMOUNT: &str = "a bit notch tad touch little slightly slight somewhat some much more most less least lot lots very way too even quite super totally completely fully entirely all whole entire any again back \
     finally always ever instead better nicer good bad nice fine great proper properly normal normally usual right annoying annoyed hate love sick tired bored boring ugly awful terrible distracting \
     weird crazy huge tiny enough time times moment while bit hard easy harder easier";

/// As far as it goes.
const MOST: &str = "max maximum full min minimum lowest highest brightest darkest loudest quietest slowest fastest";

/// What people get a computer ready for: "mute my mic for the call".
const OCCASION: &str = "call meeting movie film video stream presentation talk lecture class interview game gaming work reading writing coding school";

/// What is wrong. The plan is the cure, and `only_complains` asks whether it can be one.
const AILS: &str = "stuck broken broke acting working works work fails failing failed dead gone missing crackling stuttering frozen laggy choppy glitchy slow stopped drops dropping disconnecting \
     issue issues problem problems trouble weirdly isnt arent doesnt didnt wasnt cant couldnt wouldnt wont cannot dont shouldnt not no never";

/// What the words are for, by the start of a command or a setting. The first
/// list names the very thing. Where it has words, one of them has to be there,
/// because a name from `THINGS` can be for something wider: "make this window
/// round" has a window in it and asks for no shadow. The second list has words
/// for a part of it or for what is done to it, which prove nothing on their own.
/// "Make this bigger" names no screen.
const SAYS: &[(&str, &str, &str)] = &[
    ("theme", "", "look color colour style palette dark light"),
    ("theme bg", "", "picture image photo desktop another different new other next"),
    ("theme bg intro", "intro intros", ""),
    ("font", "", "font letters terminal everywhere default"),
    ("font cjk", "cjk chinese japanese korean glyph", "character"),
    ("display text size", "", "size word reading read default everywhere px pt pixel point interface"),
    ("bar", "", "stick place move side edge screen top panel hand along up"),
    (
        "bar background",
        "",
        "see seethrough through glass glassy frosted clear solid transparent transparency opaque blur blurry blurred",
    ),
    ("bar reset", "", "default original built builtin restore reset"),
    ("toggle bar", "", "top hidden visible see away space toggle"),
    ("dock", "", "stick place move up side edge app icon launcher screen along hand"),
    ("dock pin", "", "favorite favourite pinned pin add have"),
    ("dock unpin", "", "pin unpin favorite favourite pinned out off remove take drop anymore longer"),
    (
        "dock autohide",
        "",
        "auto autohide itself automatically hide hides hidden hiding shown visible see stay only mouse when unless until point hover",
    ),
    (
        "dock visibility",
        "",
        "auto itself automatically hide hides hidden hiding shown visible see stay mouse when unless until point hover view",
    ),
    ("shell shell toggle", "", "panel setting pick choose select see list menu connect pair device manage"),
    ("shell shell toggle omarchy.clipboard", "", "history copied copy paste pasted last"),
    ("shell shell toggle omarchy.emojis", "", "picker insert type find add"),
    ("shell shell toggle omarchy.network", "", "join connect guest"),
    ("shell shell toggle omarchy.audio", "", "output input mixer different other another"),
    ("shell shell toggle omarchy.bluetooth", "", "headphone headset speaker mouse keyboard controller earbud new"),
    ("shell shell toggle omarchy.clock", "", "month week date day"),
    ("launch about", "version info information about spec omarchy", "system detail"),
    ("hyprland corners", "", "round sharp square squared straight curve curved default"),
    (
        "hyprland window transparency",
        "through seethrough glass glassy clear solid transparent transparency translucent opaque opacity",
        "see",
    ),
    ("hyprland window gaps", "gap space spacing padding margin room", "between together rid"),
    (
        "hyprland workspace layout",
        "layout tile tiled tiling dwindle scroll scrolling float floating",
        "default new open by every everything next other another different",
    ),
    ("hyprland window single square aspect", "square aspect ratio", "single one alone shape only own"),
    ("hyprland window close all", "all every everything", "close closing quit kill shut open app program"),
    (
        "hyprland monitor scaling",
        "scale scaling scaled everything ui interface hidpi dpi screen display monitor",
        "percent zoom size bigger smaller larger",
    ),
    (
        "hyprland monitor internal",
        "laptop internal builtin built mirror mirrored mirroring duplicate clone same",
        "own only external other use",
    ),
    (
        "hyprland monitor internal mirror",
        "mirror mirrored mirroring duplicate clone same",
        "both second external tv projector other laptop picture image",
    ),
    ("toggle animations", "", "effect motion smooth slide sliding"),
    (
        "toggle fullscreen desktop",
        "zen fullscreen full distraction desktop",
        "free everything hide clutter screen mode",
    ),
    ("toggle nightlight", "", "night warm blue filter eye evening"),
    ("brightness display", "", "percent full max maximum min minimum half lowest highest level dark bright"),
    (
        "brightness keyboard",
        "",
        "behind under key percent full max maximum min minimum backlit glow glowing lit dark",
    ),
    (
        "audio output",
        "",
        "percent full max maximum min minimum half level muted silent quiet toggle computer everything",
    ),
    ("audio output volume raise", "volume sound audio music speaker loud louder quiet hear video song", ""),
    ("audio output switch", "output headphone headset speaker hdmi device", "next other another different"),
    ("audio input", "", "muted silent toggle hear off"),
    ("audio.volume", "", "percent full max maximum min minimum half level quarter"),
    ("bluetooth", "", "radio"),
    ("network band", "band ghz 5ghz 6ghz 2.4ghz 2.4 5 6", "only automatic auto stick stay network connection"),
    ("dns", "dns", "server provider default automatic router swap"),
    (
        "powerprofiles",
        "power battery energy performance saver balanced",
        "profile saving save max maximum full game longer last low plugged plug unplug unplugged charger charging cable wall outlet when everywhere always fast speed",
    ),
    (
        "capture screenshot",
        "screenshot shot shoot snapshot picture image capture snap snip grab photo screengrab screencap",
        "region area part piece section rectangle full select selected selection clipboard copy save file disk only",
    ),
    ("capture screenshot windows", "", "active current focused one single"),
    (
        "toggle idle",
        "caffeine caffeinate awake asleep sleep sleeping idle blank blanking dim dimming lock locking timeout screensaver on off",
        "auto stay stays active automatically watch watching movie film video when tonight today",
    ),
    ("toggle notification silencing", "", "silent muted popup bother interrupt interruption meeting presenting"),
    ("toggle notification silencing off", "", "show showing see hear through resume unblock allow"),
    ("shell notifications", "", "clear dismiss clean rid history last past old recent missed see"),
    ("toggle screensaver", "screensaver saver", ""),
    ("launch screensaver", "screensaver saver", ""),
    ("toggle suspend", "suspend", "sleep menu button entry option system"),
    ("reminder show", "", "list see timer upcoming pending"),
    ("reminder clear", "", "cancel every timer remove clear delete rid drop erase wipe"),
    ("default browser", "browser link", "default open web page site swap"),
    ("default terminal", "terminal console", "default swap"),
    ("default editor", "editor edit editing", "default code text open file swap"),
    ("system", "", "session everything up"),
    ("system lock", "lock", "locked away desk leaving"),
    ("system reboot", "restart restarting reboot rebooting cycle", ""),
    // "Power down" is a phrase in `NOTHING`, for it is not a way, and that leaves a star.
    ("system shutdown", "shut shutdown off down poweroff *", "power day"),
    ("system logout", "log logout sign signout exit quit end session", "out off close"),
    ("restart", "", "restart restarting restarted reset reload reloading relaunch reconnect service up"),
    ("restart shell", "shell bar dock notification clock clipboard emoji wallpaper background", "desktop"),
    ("menu summon", "", "open menu"),
    (
        "menu summon update",
        "update upgrade updated latest newest",
        "new newest version system everything check install package software download",
    ),
    ("menu summon update.config", "", "update reset default restore"),
    ("menu summon update.time", "time timezone zone clock", "sync correct wrong"),
    ("menu summon update.password", "password", ""),
    ("menu summon setup", "", "up set add configure edit config file enable login log reader"),
    (
        "menu summon learn.keybindings",
        "shortcut hotkey key binding keybinding keybind",
        "list cheat sheet cheatsheet",
    ),
    ("menu summon appearance", "", "pick picker choose select"),
    (
        "menu summon appearance.top-bar.indicators.battery",
        "battery percentage percent",
        "left show hide number level",
    ),
    ("menu summon trigger.share", "share send", "phone network someone"),
    ("menu summon trigger.tests", "test speedtest", "speed fast internet network disk measure check"),
    ("menu summon trigger.capture.text", "ocr extract copy text word", "off read screen picture image grab"),
    ("menu summon trigger.capture.color", "color colour eyedropper", "pick picker grab sample screen pixel off"),
    ("menu summon trigger.capture.qr", "qr", "scan read code"),
    (
        "menu summon trigger.capture.screenrecord",
        "record recording video film screenrecord screencast",
        "capture whole sound audio",
    ),
    ("input.sensitivity", "", "speed sensitivity sensitive tracking move moves percent default reset"),
    ("input.accel_profile", "acceleration accelerate accelerating accel", "flat raw"),
    ("input.left_handed", "left handed lefty button", "hand swap swapped"),
    ("input.natural_scroll", "scroll scrolling wheel", "natural reverse inverted invert direction"),
    ("input.scroll_factor", "scroll scrolling wheel", "speed"),
    ("input.follow_mouse", "focus", "follow window under hover over active"),
    (
        "input.touchpad.natural_scroll",
        "scroll scrolling",
        "natural reverse reversed inverted invert direction two finger",
    ),
    ("input.touchpad.scroll_factor", "scroll scrolling", "speed"),
    ("input.touchpad.tap_to_click", "tap tapping", "click clicking count"),
    ("input.touchpad.tap_and_drag", "drag dragging", "tap"),
    ("input.touchpad.drag", "drag dragging", "lock three finger"),
    ("input.touchpad.disable_while_typing", "typing type palm writing write", "disable ignore while when"),
    ("input.touchpad.clickfinger", "click", "two finger right"),
    ("input.touchpad.middle", "both emulation emulate together", "middle click button"),
    ("gesture.workspace_swipe", "swipe swiping gesture finger", "three four between"),
    ("input.repeat_rate", "repeat repeating", "rate speed hold holding held down press"),
    ("input.repeat_delay", "repeat delay", "before wait hold holding held down start begin ms milliseconds"),
    ("input.numlock", "num numlock", "lock boot startup default computer"),
    ("input.kb_layout", "layout keyboard", "language add remove second extra another type typing"),
    (
        "keyboard.caps_lock",
        "caps capslock",
        "lock remap map key nothing escape esc control super windows backspace swap swapped act trade place",
    ),
    ("keyboard.swap", "alt super win windows ctrl control", "swap swapped swapping exchange trade key left"),
    ("keyboard.compose", "compose", "key"),
    ("keyboard.layout_switch", "layout", "between key shortcut"),
    (
        "general.gaps",
        "gap space spacing padding margin room between around",
        "between size pixel px around edge together inner outer inside outside half",
    ),
    (
        "general.border_size",
        "border outline line frame",
        "width wide thickness thick thin size pixel px around edge",
    ),
    ("general.col.active", "border outline line frame", "color colour around edge active focused focussed"),
    ("general.col.inactive", "border outline line frame", "color colour around edge inactive unfocused other"),
    ("general.resize", "resize resizing", "drag dragging border edge mouse"),
    ("general.snap", "snap snapping", "edge magnet magnetic floating"),
    ("general.allow_tearing", "tearing tear", "allow game gaming play"),
    ("decoration.rounding", "round rounded rounding rounder corner", "radius pixel px size"),
    (
        "decoration.active_opacity",
        "opacity opaque through seethrough transparent transparency translucent",
        "see percent active focused",
    ),
    (
        "decoration.inactive_opacity",
        "opacity opaque through seethrough transparent transparency translucent",
        "see percent inactive unfocused other background",
    ),
    ("decoration.dim", "dim dimming dark darker darken fade", "inactive unfocused other background strength"),
    ("decoration.blur", "blur blurry blurred blurring frosted", "behind glass strong size pass effect background"),
    ("decoration.shadow", "shadow", "drop size range under behind"),
    ("scrolling.", "column", "width wide layout scrolling percent half"),
    ("dwindle.force_split", "split new", "side open next"),
    ("dwindle.preserve", "split", ""),
    ("binds.workspace", "workspace", "twice same press pressing back forth previous last"),
    ("misc.focus", "focus", "steal stealing"),
    ("misc.middle", "paste pasting", "middle click button"),
    ("misc.vrr", "vrr variable refresh gsync freesync adaptive", "rate sync game"),
    ("xwayland.", "xwayland x11", "blurry scaling scaled unscaled sharp"),
    ("cursor.inactive_timeout", "hide hides disappear", "idle second after still unused moving move"),
    ("cursor.hide_on_key_press", "typing type key keyboard", "hide hides hidden while when disappear writing"),
    ("cursor.no_warps", "warp jump jumping", "focus stay move"),
    ("cursor.zoom", "zoom magnify magnifier magnification", "enlarge in out closer near"),
    (
        "idle.",
        "",
        "after before second sec minute min hour half quarter automatically auto inactive inactivity nothing wait timeout when away",
    ),
    ("idle.lock", "lock locking", "computer"),
    ("idle.screensaver", "screensaver saver", ""),
    ("clock.", "clock time", "format"),
    ("clock.hours", "hour 24 12 am pm am/pm military american 24hour 12hour 24h 12h", "format"),
    ("clock.seconds", "second", "add"),
    ("clock.style", "date day weekday iso week", "time next top"),
];

/// Plans that go one way although their command does not say so, with the words
/// that ask for it. The model falls back to a mute when it is lost.
const TELLS: &[(&str, &str)] = &[
    ("audio output volume mute", "mute muted unmute silence silent quiet off on no stop shut kill toggle hush"),
    ("audio input mute", "mute muted unmute silence silent off on stop shut kill toggle hear hears"),
    (
        "toggle notification silencing",
        "disturb dnd silence silent quiet mute muted unmute off on no stop block hide pause disable enable dont never resume toggle popup fewer less",
    ),
    (
        "toggle notification silencing off",
        "disturb dnd silence silent quiet mute muted unmute off stop disable enable on never resume back again allow show showing see hear let through unblock",
    ),
    (
        "capture screenshot fullscreen",
        "full fullscreen whole entire all everything screen display monitor desktop",
    ),
    ("capture screenshot windows", "window app"),
    (
        "capture screenshot region",
        "region area part piece section rectangle select selected selection portion corner crop",
    ),
    ("hyprland workspace layout default floating", "float floating"),
    ("hyprland workspace layout default scrolling", "scroll scrolling column"),
    ("hyprland workspace layout default dwindle", "dwindle tile tiled tiling split normal default standard"),
    // What the model writes, and `modern` makes the line below of it.
    (
        "dock autohide off",
        "always all visible stay keep permanent permanently constantly never dont show showing off no not stop disable without",
    ),
    ("dock visibility always", "always all visible stay keep permanent permanently constantly never dont"),
    (
        "powerprofiles set autodetect power-saver",
        "save saver saving saves last longer long low less battery eco economy",
    ),
    ("powerprofiles set ac power-saver", "save saver saving saves last longer long low less eco economy"),
    ("powerprofiles set battery power-saver", "save saver saving saves last longer long low less eco economy"),
    (
        "powerprofiles set autodetect performance",
        "performance fast faster fastest speed max maximum full turbo boost power",
    ),
    ("powerprofiles set ac performance", "performance fast faster fastest speed max maximum full turbo boost"),
    (
        "powerprofiles set battery performance",
        "performance fast faster fastest speed max maximum full turbo boost",
    ),
    ("powerprofiles set autodetect balanced", "balanced balance normal default middle medium back off regular"),
    ("powerprofiles set ac balanced", "balanced balance normal default middle medium back regular"),
    ("powerprofiles set battery balanced", "balanced balance normal default middle medium back regular"),
    ("keyboard.caps_lock escape", "escape esc"),
    ("keyboard.caps_lock swap_escape", "escape esc"),
    ("keyboard.caps_lock ctrl", "ctrl control"),
    ("keyboard.caps_lock swap_ctrl", "ctrl control"),
    ("keyboard.caps_lock super", "super win windows meta"),
    ("keyboard.caps_lock backspace", "backspace delete"),
    ("keyboard.caps_lock off", "off nothing disable no kill never dont stop remove useless"),
    ("keyboard.caps_lock default", "default normal back again reset undo regular usual dont"),
    ("dock pin", "dock pin pinned favorite favourite"),
    ("menu summon install", "install installed add get download set need want put grab"),
    ("menu summon remove", "remove uninstall delete rid take drop purge wipe off throw toss ditch"),
];

/// Words that ask for a way beside the ones in `WAYS`.
const ALSO: &[(&str, &str)] = &[
    ("off", "without not never dont shouldnt cut drop enough delete rid"),
    (
        "up",
        "more add extra round rounded rounder stronger thick thicker max maximum full bump stretch widen speed",
    ),
    (
        "down",
        "cut weaker closer tight tighter low slow slows slowly squeeze thin soft softer sooner earlier quicker shorten slim",
    ),
    ("next", "another different new other change random cycle fresh"),
    ("close", "finish"),
];

/// What the keyboard layouts are called.
const LANGUAGES: &[(&str, &str)] = &[
    ("us", "us american english usa"),
    ("us-intl", "us international intl"),
    ("gb", "uk gb british english"),
    ("ie", "irish"),
    ("ca", "canadian"),
    ("au", "australian"),
    ("de", "german germany deutsch qwertz"),
    ("at", "austrian"),
    ("ch", "swiss german french"),
    ("fr", "french france azerty"),
    ("be", "belgian"),
    ("nl", "dutch"),
    ("es", "spanish spain"),
    ("latam", "latin american"),
    ("pt", "portuguese"),
    ("br", "brazilian portuguese"),
    ("it", "italian"),
    ("dk", "danish"),
    ("se", "swedish"),
    ("no", "norwegian"),
    ("fi", "finnish"),
    ("is", "icelandic"),
    ("pl", "polish"),
    ("cz", "czech"),
    ("sk", "slovak"),
    ("hu", "hungarian"),
    ("ro", "romanian"),
    ("hr", "croatian"),
    ("si", "slovenian"),
    ("ee", "estonian"),
    ("lv", "latvian"),
    ("lt", "lithuanian"),
    ("tr", "turkish"),
    ("gr", "greek"),
    ("bg", "bulgarian"),
    ("rs", "serbian"),
    ("ru", "russian"),
    ("ua", "ukrainian"),
    ("il", "hebrew"),
    ("ara", "arabic"),
    ("jp", "japanese"),
    ("kr", "korean"),
];

/// A value under the name people have for it.
const VALUES: &[(&str, &str)] = &[
    ("default editor nvim", "neovim"),
    ("dock pin code", "vscode vs visual studio"),
    ("dock unpin code", "vscode vs visual studio"),
    ("default editor code", "vscode vs visual studio"),
    ("default editor sublime_text", "sublime"),
    ("theme set Matte Black", "mat matt"),
    ("font set Caskaydia", "cascadia"),
    ("font set JetBrains", "jetbrains mono"),
    ("dns Cloudflare", "1.1.1.1"),
    ("dns Google", "8.8.8.8"),
    ("dns DHCP", "default normal router automatic provider reset back own usual"),
];

/// Plans with a name in them that the request has to have as well.
const NAMED: &[&str] = &["theme set", "font set", "default ", "dns ", "input.kb_layout", "general.col.", "dock pin", "dock unpin"];

/// Who says one of these wants another one or other settings. That is no wish
/// to turn the thing off: "change the screensaver".
const CHANGES: &str = "change changed changing set setting switch switching pick choose select adjust tweak configure edit swap replace use using new another different other";

const TWICE: &str = "double twice";

/// Words for an amount where the request has no digit.
const COUNTS: &str =
    "one two three four five six seven eight nine ten eleven twelve fifteen twenty thirty forty fifty sixty seventy eighty ninety hundred half third quarter full max \
     maximum min minimum all lowest highest top bottom zero no off none double twice reset default up down";

fn one_of(word: &str, list: &str) -> bool {
    crate::request::in_list(list, word) || word.strip_suffix('s').is_some_and(|one| crate::request::in_list(list, one))
}

fn known(word: &str) -> bool {
    // A picture such as a note says nothing.
    let is_word = word.chars().any(char::is_alphanumeric);
    !is_word || [SMALL, AMOUNT, AILS].iter().any(|list| one_of(word, list)) || STATES.contains(&word)
}

/// Whether the word holds a sentence together or says how much or when.
pub(super) fn is_passed_over(word: &str) -> bool {
    known(word) || one_of(word, ASIDE)
}

/// Whether the model has met the word. A build without it has no plans to check.
fn has_met(word: &str) -> bool {
    #[cfg(any(feature = "llama", test))]
    return request::is_known(word);
    #[cfg(not(any(feature = "llama", test)))]
    return !word.is_empty();
}

/// Whether the word is in a list for some command. "Last" is no slip of "least".
fn is_listed(word: &str) -> bool {
    let parts = SAYS.iter().flat_map(|(_, names, parts)| [*names, *parts]);
    let others = TELLS.iter().chain(ALSO).chain(VALUES).chain(LANGUAGES).map(|(_, words)| *words);
    parts.chain(others).chain([MOST, OCCASION, COUNTS]).any(|list| one_of(word, list))
}

/// Whether the word is one of the words of this thing.
fn is_in_a_name_of(thing: &str, word: &str) -> bool {
    let names = THINGS.iter().filter(|(name, _)| *name == thing).flat_map(|(_, names)| names.iter());
    names.flat_map(|name| name.split(' ')).any(|part| part == word || word.strip_suffix('s') == Some(part))
}

/// The ways a word alone stands for. With "too" in front "fast" asks for slower.
fn ways_of(word: &str) -> impl Iterator<Item = &'static str> + '_ {
    let is = move |name: &&str| *name == word || name.strip_prefix("too ") == Some(word);
    WAYS.iter().filter(move |(_, _, words)| words.iter().any(&is)).map(|(way, ..)| *way)
}

impl Does {
    fn says(&self) -> impl Iterator<Item = &'static (&'static str, &'static str, &'static str)> + '_ {
        SAYS.iter().filter(|(start, ..)| self.line.starts_with(start))
    }

    /// The words of the menu entry it opens. The last part of a label is its name.
    fn label(&self) -> &'static str {
        self.line.strip_prefix("menu summon ").and_then(policy::menu_label).unwrap_or("")
    }

    /// Whether the word is a value of it, or what people call that value.
    fn has_value(&self, word: &str) -> bool {
        let called = |table: &[(&str, &str)], start: &dyn Fn(&str) -> bool| table.iter().any(|(name, words)| start(name) && one_of(word, words));
        let in_it = |own: &String| own.trim_end_matches('s') == word.trim_end_matches('s') || word.len() > 3 && own.contains(word);
        let in_label = || {
            self.label()
                .split(" > ")
                .last()
                .is_some_and(|name| name.to_lowercase().split(' ').any(|part| plain(part) == word))
        };
        let is_language = || self.line.starts_with("input.kb_layout ") && called(LANGUAGES, &|code| self.line.ends_with(code));
        self.words.iter().skip(self.route).any(in_it) || in_label() || called(VALUES, &|start| self.line.starts_with(start)) || is_language()
    }

    /// Whether the word is the name of what it changes.
    fn is_named_by(&self, word: &str) -> bool {
        let names = self.says().filter(|(_, names, _)| !names.is_empty()).max_by_key(|(start, ..)| start.len());
        match names {
            Some((_, names, _)) => one_of(word, names),
            None => self.things.iter().any(|thing| is_in_a_name_of(thing, word)),
        }
    }

    /// Whether the word is for this, by its name, as a part of it or as a value.
    fn has_use_for(&self, word: &str) -> bool {
        let in_label = || self.label().to_lowercase().split([' ', '-']).any(|part| plain(part) == word);
        self.says().any(|(_, names, parts)| one_of(word, names) || one_of(word, parts))
            || self.things.iter().any(|thing| is_in_a_name_of(thing, word))
            || self.has_value(word)
            || in_label()
    }

    /// The words that ask for it where its command says no way.
    fn tells(&self) -> Option<&'static (&'static str, &'static str)> {
        TELLS.iter().filter(|(start, _)| self.line.starts_with(start)).max_by_key(|(start, _)| start.len())
    }

    fn doubles(&self) -> bool {
        self.line.ends_with("up 100%")
    }

    /// Whether it turns something the other way, whichever that is.
    fn flips(&self) -> bool {
        let is_alone = self.line.starts_with("toggle ") && self.words.len() <= self.route;
        let is_told = self.line.ends_with("toggle") && ["audio ", "hyprland window ", "decoration."].iter().any(|start| self.line.starts_with(start));
        self.ways.is_empty() && (is_alone || is_told || self.line == "audio input mute")
    }

    /// Whether a word that points some way is heard by this. What sets a number
    /// is right for "turn it up to 50".
    fn goes(&self, word: &str) -> bool {
        let flips = self.ways.is_empty() && self.line.contains("toggle") || self.flips();
        let heard = |way: &str| match way {
            _ if self.ways.contains(&way) => true,
            "off" | "close" => self.less || self.ends || self.no_way || flips,
            "on" | "open" => !self.less || self.no_way || flips,
            "up" | "down" => !self.numbers.is_empty() || self.no_way,
            _ => false,
        };
        ways_of(word).any(heard)
    }
}

impl Said {
    /// With the words that have a slip in them put right, where that makes a
    /// word that is looked for here. The model reads them like that, too.
    fn mended(&self, does: &[Does]) -> Said {
        let wanted = || {
            let of_plan = does.iter().flat_map(|does| {
                let said = does.says().flat_map(|(_, names, parts)| [*names, *parts]).flat_map(|list| list.split(' '));
                let things = does
                    .things
                    .iter()
                    .flat_map(|thing| THINGS.iter().filter(move |(name, _)| name == thing))
                    .flat_map(|(_, names)| names.iter())
                    .flat_map(|name| name.split(' '));
                said.chain(things).chain(does.words.iter().map(String::as_str))
            });
            let ways = WAYS
                .iter()
                .flat_map(|(_, _, words)| words.iter())
                .map(|word| word.strip_prefix("too ").unwrap_or(word))
                .filter(|word| !word.contains(' '));
            let values = VALUES.iter().chain(LANGUAGES).chain(TELLS).chain(ALSO).flat_map(|(_, words)| words.split(' '));
            [SMALL, AMOUNT, AILS, PLACE]
                .into_iter()
                .flat_map(|list| list.split(' '))
                .chain(of_plan)
                .chain(ways)
                .chain(values)
        };
        let mend = |word: &String| {
            let used = || does.iter().any(|does| does.has_use_for(word) || does.goes(word));
            if word.len() < 4 || known(word) || is_listed(word) || has_met(word) && !request::is_no_word(word) || used() {
                return word.clone();
            }
            // `is_near` is slow, and a slip leaves the first letter in the first two places.
            let may_be = |right: &&str| right.chars().next().is_some_and(|first| word.chars().take(2).any(|letter| letter == first));
            let right = wanted()
                .filter(may_be)
                .find(|right| request::is_near(word, right) || word.strip_suffix('s').is_some_and(|one| request::is_near(one, right)));
            right.map_or(word.clone(), String::from)
        };
        let mut words: Vec<String> = self.words.iter().map(mend).collect();
        // "Turn of the touchpad" has one letter too few to be in any list.
        if let Some(at) = words.windows(2).position(|two| ["turn", "switch"].contains(&two[0].as_str()) && two[1] == "of") {
            words[at + 1] = "off".into();
        }
        Said { words, part: self.part.clone() }
    }

    /// Whether no word asks for the thing or the way of one of these actions.
    fn is_bare(&self, does: &[Does]) -> bool {
        let named = self.things();
        let (asked, forbidden) = self.ways();
        let says = |list: &str| self.words.iter().any(|word| one_of(word, list));
        // "Off" and "10" are values as well, and name nothing.
        let is_a_name = |word: &str| ways_of(word).next().is_none() && !word.starts_with(|c: char| c.is_ascii_digit());
        does.iter().any(|does| {
            let tells = does.tells().is_none_or(|(_, words)| says(words));
            if does.binds {
                // "System monitor" is an app, and its second word is no screen.
                let is_other = |named: &&Named| named.words.contains(' ') && !named.things.iter().any(|thing| does.things.contains(thing));
                let others: Vec<&str> = named.iter().filter(is_other).flat_map(|named| named.words.split(' ')).collect();
                // An address is a word of its own in the request.
                let mut pieces = self
                    .words
                    .iter()
                    .filter(|word| !others.contains(&word.as_str()))
                    .flat_map(|word| word.split(|c: char| !c.is_alphanumeric()));
                return !does.words.is_empty() && !pieces.any(|word| does.is_named_by(word) || does.has_value(word));
            }
            if does.anything {
                // No folder and no shadow can be pinned.
                let no_app = does.line.starts_with("dock pin") && ["folder", "file", "trash", "shadow"].iter().any(|name| does.line.ends_with(name));
                // "Remove the bloat" says nothing of a dock.
                let named = !does.line.starts_with("dock")
                    || says("dock pin unpin pinned launcher favorite favourite") && self.words.iter().any(|word| does.has_value(word)) && !self.is_no_app(does);
                return !tells || no_app || !named;
            }
            let touches = |named: &Named| named.things.iter().any(|thing| does.things.contains(thing));
            let is_narrow = does.says().any(|(_, names, _)| !names.is_empty());
            let thing = !is_narrow && named.iter().any(touches) || self.words.iter().any(|word| does.is_named_by(word) || does.has_value(word) && is_a_name(word));
            let named_right = !NAMED.iter().any(|start| does.line.starts_with(start)) || self.words.iter().any(|word| does.has_value(word));
            let also = |way: &str| ALSO.iter().any(|(name, words)| *name == way && says(words));
            // "Get rid of the border" asks for a border of 0.
            let none = does.line.ends_with(" 0") && (asked.contains(&"off") || also("off"));
            // A step such as `+10%` and a clock with 24 hours are no amounts.
            let counts = !does.numbers.is_empty() && !does.line.ends_with("+10%") && !does.line.ends_with("10%-") && !does.line.starts_with("clock.");
            let counted = !counts
                || none
                || says(COUNTS)
                || ["an hour", "a minute", "a quarter"].iter().any(|one| self.has(one))
                || self.words.iter().any(|word| word.contains(|c: char| c.is_ascii_digit()));
            let way = match does.ways[..] {
                // The name of a switch alone asks for it: "tap to click".
                [] if does.flips() => !asked.is_empty() || !forbidden.is_empty() || !says(CHANGES),
                [] | ["on" | "open"] => true,
                [way] => asked.contains(&way) || !forbidden.is_empty() || also(way) || does.doubles() && says(TWICE),
                _ => true,
            };
            !thing || !way || !tells || !named_right || !counted
        })
    }

    /// Whether the name of an app in the dock is a word for something else. "A
    /// clock" is no app, and "the noise" is none that anybody knows.
    fn is_no_app(&self, does: &Does) -> bool {
        let at = self.words.iter().position(|word| does.has_value(word));
        let before = at.and_then(|at| at.checked_sub(1)).map_or("", |at| self.words[at].as_str());
        let word = at.map_or("", |at| self.words[at].as_str());
        let is_an_app = || crate::apps::is_known(word) || crate::apps::is_plain(word) || is_in_a_name_of("app", word);
        match before {
            "a" | "an" | "some" => !is_in_a_name_of("app", word),
            "the" | "this" | "that" | "these" | "those" => !is_an_app(),
            _ => false,
        }
    }

    /// The parts that only tell why: "turn off the laptop screen, I use the big
    /// one". One with a wish in it is no remark, and neither is the only part.
    /// "I mean the phone" and "it's the top one" tell which one is meant.
    pub(super) fn remarks(&self) -> Vec<usize> {
        const TELLS_WHY: &[&str] = &[
            "i", "im", "ive", "because", "since", "so", "its", "theres", "we", "people", "nobody", "somebody", "someone", "everyone", "he", "she", "they",
        ];
        const WISHES: &str = "want need like should would only but when if until unless except not dont never no to make turn";
        let mut all = self.part.clone();
        all.dedup();
        let of = |part: usize| self.words.iter().zip(&self.part).filter(move |(_, at)| **at == part).map(|(word, _)| word.as_str());
        let says_which = |part: usize| {
            let start: Vec<&str> = of(part).take(2).collect();
            of(part).any(|word| ["mean", "meant"].contains(&word)) || matches!(start[..], ["its", "the" | "my" | "that" | "only"])
        };
        let tells = |part: &usize| of(*part).next().is_some_and(|word| TELLS_WHY.contains(&word)) && !of(*part).any(|word| one_of(word, WISHES)) && !says_which(*part);
        let told: Vec<usize> = all.iter().copied().filter(tells).collect();
        if told.len() < all.len() {
            told
        } else {
            Vec::new()
        }
    }

    /// Whether the word there is the hour at which something should get more or less.
    fn is_an_hour(&self, at: usize) -> bool {
        let word = |at: usize| self.words.get(at).map_or("", String::as_str);
        let hour = word(at).trim_end_matches(['a', 'p', 'm']).parse::<u8>().is_ok_and(|hour| (1..=12).contains(&hour));
        let moves = || self.ways().0.iter().any(|way| ["up", "down"].contains(way));
        hour && at > 0 && word(at - 1) == "at" && !["percent", "pixel", "pixels", "px"].contains(&word(at + 1)) && moves()
    }

    /// The words that are neither for these actions nor for the sentence.
    fn unused(&self, does: &[Does]) -> Vec<String> {
        let in_a_remark = self.remarks();
        let is_named = |does: &Does| self.words.iter().any(|word| does.is_named_by(word));
        let all_named = does.iter().all(is_named);
        let used = |(at, word): &(usize, &String)| {
            if in_a_remark.contains(&self.part[*at]) || all_named && one_of(word, PLACE) {
                return true;
            }
            if self.is_a_network(*at, does) {
                return true;
            }
            // "A screenshot of this window" is not one of the whole screen.
            if one_of(word, "window")
                && does
                    .iter()
                    .all(|does| does.line.starts_with("capture screenshot fullscreen") || does.line.starts_with("capture screenshot region"))
            {
                return false;
            }
            // One step up is not "to the max".
            let is_most = one_of(word, MOST) || *word == "way" && *at > 1 && self.words[at - 2..*at] == ["all", "the"];
            if is_most
                && does
                    .iter()
                    .any(|does| [" up", " down", "=up", "=down", "+10%", " 10%-"].iter().any(|step| does.line.ends_with(step)))
            {
                return false;
            }
            // "For the meeting" says when it matters, and the plan is the same.
            if one_of(word, OCCASION) && self.words[..*at].iter().rev().take(3).any(|word| word == "for") {
                return true;
            }
            // "Brighter at 6" has an hour in it, and "brightness at 40" has none.
            if self.is_an_hour(*at) && does.iter().any(|does| !does.timed && !does.numbers.is_empty()) {
                return false;
            }
            let number = word.starts_with(|c: char| c.is_ascii_digit());
            let also = |does: &Does| {
                let goes = |way: &&str| does.ways.contains(way) || does.no_way || *way == "off" && does.line.ends_with(" 0");
                ALSO.iter().any(|(way, words)| goes(way) && one_of(word, words))
            };
            let twice = |does: &Does| does.doubles() && one_of(word, TWICE);
            *word == "*" || number || known(word) || does.iter().any(twice) || does.iter().any(|does| does.has_use_for(word) || does.goes(word) || also(does))
        };
        self.words.iter().enumerate().filter(|word| !used(word)).map(|(_, word)| word.clone()).collect()
    }
}

/// What a key does, in the words of its label and its target. None for a key
/// that presses another one, which goes by many names.
pub(super) fn words_of(label: &str, target: &BindTarget) -> Vec<String> {
    let target = match target {
        BindTarget::Key(_) => return Vec::new(),
        BindTarget::Do(name) => bind::action(name).map_or(name.clone(), |(label, _)| format!("{name} {label}")),
        BindTarget::Run(argv) => argv.join(" "),
        BindTarget::Omarchy(name) | BindTarget::Launch(name) | BindTarget::Webapp(name) | BindTarget::Tui(name) | BindTarget::Menu(name) | BindTarget::Panel(name) => name.clone(),
    };
    let words = format!("{label} {target}").to_lowercase();
    words.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).map(String::from).collect()
}

/// Words at the start of an order, with the things on a desktop it can be for.
/// People have windows, lights and a bar of their own, so "close the bar" and
/// "turn off the lights" are not here.
const ORDERS: &[(&str, &str)] = &[
    (
        "turn switch disable enable activate deactivate toggle stop start",
        "sound output music microphone wifi bluetooth vpn notification quiet brightness nightlight keylight screen monitor theme touchpad touchscreen animation screensaver \
         recording gaps workspace saver",
    ),
    (
        "set change make put use lower raise increase decrease reduce dim brighten",
        "sound output music microphone brightness nightlight keylight screen theme wallpaper font gaps animation notification quiet saver",
    ),
    ("mute unmute silence pause resume play skip", "sound music microphone notification"),
    ("hide show", "bar dock notification clipboard calendar emoji"),
    ("open clear", "clipboard calendar emoji notification"),
    ("take grab", "screenshot"),
    ("record", "screen"),
    ("keep", "screen sleep"),
    ("lock", "screen computer"),
    ("go", "workspace"),
];

/// Names of these things that are for something at home as well, and the word
/// that makes a sound check of a sound.
const AT_HOME: &str = "light desktop movie video album podcast playlist headphone headset earbud airpod toast banner alert backdrop zoom check";

/// When something is meant to happen, and what people add at the end.
const ASIDE: &str =
    "second minute min hour day week today tonight tomorrow morning noon afternoon evening night am pm a.m p.m oclock later soon asap sharp cheers mate remind reminder";

/// Where one sentence or one part of a list ends and the next one starts.
pub(super) fn parts_of(request: &str) -> Vec<String> {
    let words: Vec<String> = request
        .split_whitespace()
        .map(|word| word.strip_suffix(['.', '!', '?']).map_or(word.to_string(), |word| format!("{word},")))
        .collect();
    request::parts(&words.join(" "))
}

/// Whether this part of a request is an order to the desktop: "volume to 40".
fn is_order(part: &Said, does: &[Does]) -> bool {
    const POLITE: &[&str] = &["please", "can", "could", "you", "just", "also", "the", "my"];
    let words: Vec<&str> = part.words.iter().map(String::as_str).skip_while(|word| POLITE.contains(word)).collect();
    let [first, rest @ ..] = &words[..] else { return false };
    let named = part.things();
    let is_used = |word: &str| known(word) || one_of(word, PLACE) || is_listed(word) || ways_of(word).next().is_some() || word.starts_with(|c: char| c.is_ascii_digit());
    let is_named = |word: &str| named.iter().any(|named| named.words.split(' ').any(|part| part == word));
    let ordered = ORDERS.iter().any(|(verbs, _)| one_of(first, verbs));
    if words.iter().any(|word| one_of(word, AT_HOME)) && !part.has("night light") || ["put up", "show up"].iter().any(|start| part.has(start)) {
        return false;
    }
    // The model has the name of an app in a list of its own.
    let opens = ["open", "launch", "start", "run", "close", "quit"].contains(first);
    let app: Vec<&&str> = rest.iter().filter(|word| !known(word)).collect();
    if opens && matches!(app[..], [app] if crate::apps::is_known(app)) {
        return true;
    }
    if !words
        .iter()
        .all(|word| is_used(word) || is_named(word) || one_of(word, "saver saving") || ordered && word == first)
    {
        return false;
    }
    let (asked, forbidden) = part.ways();
    let points = !asked.is_empty() || !forbidden.is_empty() || words.iter().any(|word| word.starts_with(|c: char| c.is_ascii_digit()));
    // "Remind me in an hour to stretch and dim the screen" may have an action for it.
    let is_done = |named: &Named| named.things.iter().any(|thing| does.iter().any(|does| !does.reminds && does.things.contains(thing)));
    if named.iter().any(is_done) {
        return false;
    }
    let saves = words.iter().any(|word| one_of(word, "saver saving"));
    let is_for = |things: &str| saves && one_of("saver", things) || named.iter().flat_map(|named| &named.things).any(|thing| things.split(' ').any(|one| one == *thing));
    // "Change the screen" is what somebody does with a screwdriver.
    let needs_a_way = ["turn", "make", "put"].contains(first) || named.iter().all(|named| named.things.contains(&"screen") || named.things.contains(&"sleep"));
    let has_a_way = points || ["lock", "record"].contains(first) || *first == "keep" && part.has("awake");
    if ordered {
        return ORDERS.iter().any(|(verbs, things)| one_of(first, verbs) && is_for(things)) && (has_a_way || !needs_a_way);
    }
    // "Brightness 20", "next wallpaper" and "dark mode on".
    let leads = is_named(first) || ways_of(first).next().is_some();
    leads && points && is_for(ORDERS[0].1) || leads && points && is_for(ORDERS[1].1)
}

/// The part of a request that the plan for a reminder leaves out or has in its
/// text although it is an order: "remind me in 30 minutes to move the car and
/// mute the sound".
pub(super) fn order_in_a_text(request: &str, does: &[Does]) -> Option<String> {
    const REMINDS: &[&str] = &["ping", "nudge", "tell", "wake", "know"];
    let text: Vec<&String> = does.iter().filter(|does| does.reminds).flat_map(|does| &does.words).collect();
    if text.is_empty() {
        return None;
    }
    let parts = parts_of(request);
    let said: Vec<Said> = parts.iter().map(|part| Said::new(part).spelled()).collect();
    let asks = |said: &Said| said.things().iter().any(|named| named.things.contains(&"reminder")) || said.words.iter().any(|word| REMINDS.contains(&word.as_str()));
    let reminds = said.iter().position(asks)?;
    // "Remind me to pack in an hour. Bring the charger."
    let is_lost = |part: &Said| {
        const WHY: &[&str] = &["i", "im", "ive", "its", "it", "because", "so", "since", "we", "he", "she", "they"];
        let told = part.words.first().is_some_and(|word| WHY.contains(&word.as_str()));
        let mut own = part
            .words
            .iter()
            .filter(|word| *word != "*" && !known(word) && !one_of(word, ASIDE) && !word.starts_with(|c: char| c.is_ascii_digit()))
            .peekable();
        !told && does.len() == 1 && own.peek().is_some() && !own.any(|word| text.iter().any(|one| *one == word || request::is_near(word, one)))
    };
    let at = (0..parts.len()).find(|at| *at != reminds && (is_order(&said[*at], does) || *at > reminds && is_lost(&said[*at])))?;
    Some(parts[at].clone())
}

/// Whether no word asks for the thing or the way of one of these actions.
pub(super) fn is_bare(said: &Said, does: &[Does]) -> bool {
    said.mended(does).is_bare(does)
}

/// The words of the request that no action is for. The first word of it if no
/// word asks for the thing or the way of an action.
pub(super) fn unasked(said: &Said, does: &[Does]) -> Vec<String> {
    let said = said.mended(does);
    if said.is_bare(does) {
        return said.words.iter().take(1).cloned().collect();
    }
    // The name or the text of these may hold any word. The name of an app in
    // the dock is one or two, so the others count.
    if does.iter().any(|does| does.anything && !does.line.starts_with("dock ")) {
        return Vec::new();
    }
    said.unused(does)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd(line: &str) -> Action {
        Action::Cmd {
            argv: line.split(' ').map(String::from).collect(),
        }
    }

    fn set(key: &str, to: &str) -> Action {
        Action::Set { key: key.into(), to: to.into() }
    }

    fn lock_with(keys: &str) -> Action {
        Action::Bind {
            keys: keys.into(),
            label: "Lock".into(),
            target: BindTarget::Run(vec!["system".into(), "lock".into()]),
        }
    }

    fn panel(name: &str) -> Action {
        Action::Bind {
            keys: "SUPER + D".into(),
            label: "Monitor".into(),
            target: BindTarget::Panel(name.into()),
        }
    }

    /// The words of the request nothing is for, or its first one if nothing asks for the plan.
    fn unused(request: &str, action: Action) -> Vec<String> {
        unasked(&Said::new(request), &[Does::of(&action).unwrap()])
    }

    /// The plans the model of 0.7.0 was sure of, whatever the request said. They
    /// are from half b of the everyday requests, which was unread before.
    #[test]
    fn the_wrong_plans_of_the_everyday_requests_are_guesses() {
        let away = || {
            vec![Action::Cmd {
                argv: vec!["reminder".into(), "30".into(), "move the car and mute the sound".into()],
            }]
        };
        for (request, actions) in [
            ("I want notifications again.", vec![cmd("toggle notification silencing")]),
            ("Make this bigger", vec![cmd("hyprland monitor scaling up")]),
            ("play the sound through the hdmi", vec![cmd("audio output volume mute-toggle")]),
            ("24 hour clock with seconds", vec![set("clock.hours", "24")]),
            ("remind me in 30 minutes to move the car and mute the sound", away()),
        ] {
            assert!(!left_over(request, &actions).is_empty(), "{request}");
        }
    }

    #[test]
    fn a_plan_needs_a_word_for_its_thing() {
        for (request, action) in [
            ("make this bigger", cmd("hyprland monitor scaling up")),
            ("make this window round", cmd("hyprland window gaps toggle")),
            ("turn it off", cmd("toggle nightlight off")),
            ("put the folder in the dock", cmd("dock pin folder")),
            ("add a separator to the dock", cmd("dock pin separator")),
            ("put the kettle in the dock", cmd("dock pin kettle")),
            ("remove the bloat", cmd("dock unpin bloat")),
            ("remove discord", cmd("dock unpin discord")),
            ("ctrl+alt+delete for the system monitor", panel("omarchy.monitor")),
            ("super+k opens the calendar", lock_with("SUPER + K")),
        ] {
            assert_eq!(unused(request, action).len(), 1, "{request}");
        }
        for (request, action) in [
            ("make everything bigger", cmd("hyprland monitor scaling up")),
            ("no gaps between my windows", cmd("hyprland window gaps toggle")),
            ("turn the night light off", cmd("toggle nightlight off")),
            ("put spotify in the dock", cmd("dock pin spotify")),
            ("put the calculator in the dock", cmd("dock pin calculator")),
            ("take krita off the dock", cmd("dock unpin krita")),
            ("super+d opens the display panel", panel("omarchy.monitor")),
            ("super+k locks the computer", lock_with("SUPER + K")),
        ] {
            assert_eq!(unused(request, action), [""; 0], "{request}");
        }
    }

    #[test]
    fn a_plan_needs_words_for_its_way_and_its_value() {
        for (request, action) in [
            ("show the sound", cmd("audio output volume mute-toggle")),
            ("i want to see my notifications", cmd("toggle notification silencing")),
            ("make the gaps nicer", set("general.gaps_in", "up")),
            ("make the window gaps bigger", set("general.gaps_in", "12")),
            ("use another keyboard layout", set("input.kb_layout", "it")),
            ("save a screenshot", cmd("capture screenshot fullscreen")),
            ("change my default terminal", cmd("default terminal kitty")),
            // A switch that is only flipped is no answer to a wish for other settings.
            ("change the screensaver", cmd("toggle screensaver")),
            ("set the animations", cmd("toggle animations")),
            ("change my mic", cmd("audio input mute")),
            ("dock only when I need it", cmd("dock autohide off")),
            ("change the blur", set("decoration.blur.enabled", "toggle")),
            ("turn on the battery percentage", cmd("menu summon appearance.top-bar.indicators.battery-percentage-off")),
        ] {
            assert_eq!(unused(request, action).len(), 1, "{request}");
        }
        for (request, action) in [
            ("silence the sound", cmd("audio output volume mute-toggle")),
            ("no more notifications", cmd("toggle notification silencing")),
            ("make the gaps bigger", set("general.gaps_in", "up")),
            ("set the window gaps to 12", set("general.gaps_in", "12")),
            ("use the italian keyboard layout", set("input.kb_layout", "it")),
            ("save a screenshot of the whole screen", cmd("capture screenshot fullscreen")),
            ("make the screen a little brighter", cmd("brightness display +10%")),
            ("show am and pm on the clock", set("clock.hours", "12")),
            ("toggle the animations", cmd("toggle animations")),
            ("turn off the battery percentage", cmd("menu summon appearance.top-bar.indicators.battery-percentage-off")),
            ("set the keyboard to us international", set("input.kb_layout", "us-intl")),
            ("double the gaps", set("general.gaps_in", "up 100%")),
            ("always show the dock", cmd("dock autohide off")),
            ("get rid of the border", set("general.border_size", "0")),
            ("screensaver after an hour", set("idle.screensaver", "1h")),
        ] {
            assert_eq!(unused(request, action), [""; 0], "{request}");
        }
    }

    #[test]
    fn every_word_is_for_the_plan_or_for_the_sentence() {
        for (request, action, word) in [
            ("24 hour clock with seconds", set("clock.hours", "24"), "seconds"),
            ("delete my last reminder", cmd("reminder clear"), "last"),
            ("turn the keyboard light to the max", cmd("brightness keyboard up"), "max"),
            ("screenshot of the whole window", cmd("capture screenshot fullscreen"), "window"),
            ("mute the sound of the washing machine", cmd("audio output muted on"), "washing"),
            ("put firefox first in the dock", cmd("dock pin firefox"), "first"),
            // The hour went into the plan.
            ("screen brighter at 6", cmd("brightness display 6%"), "6"),
            ("volume up at 7", set("audio.volume", "up 7%"), "7"),
            ("turn the keyboard light all the way up", cmd("brightness keyboard up"), "way"),
        ] {
            assert_eq!(unused(request, action), [word], "{request}");
        }
        assert_eq!(unused("mute the sound, I mean the phone", cmd("audio output muted on")), ["mean", "phone"]);
        assert_eq!(unused("bigger gaps, it's the top ones", set("general.gaps_in", "up")), ["top", "ones"]);
        for (request, action) in [
            ("could you please mute the sound on my laptop, thanks", cmd("audio output muted on")),
            ("mute my mic for the call", cmd("audio input muted on")),
            ("turn off the laptop screen, i sit at the big one", cmd("hyprland monitor internal off")),
            // A slip is read the way the model reads it, and "last" is none.
            ("mute the souund on my latpop", cmd("audio output muted on")),
            ("turn of the nightlight", cmd("toggle nightlight off")),
            ("brightness at 6", cmd("brightness display 6%")),
            ("volume down at 30 percent", set("audio.volume", "30%")),
            ("add seconds to the clock", set("clock.seconds", "on")),
            ("put 10 pixels between my windows", set("general.gaps_in", "10")),
            ("dock that hides itself", cmd("dock visibility hidden")),
            ("firefox in the dock please", cmd("dock pin firefox")),
            ("lock the computer after half an hour", set("idle.lock", "30m")),
            ("screenshot the active window", cmd("capture screenshot windows")),
            ("install updates", cmd("menu summon update.omarchy")),
            ("save battery when unplugged", cmd("powerprofiles set battery power-saver")),
        ] {
            assert_eq!(unused(request, action), [""; 0], "{request}");
        }
    }

    #[test]
    fn an_order_in_the_text_of_a_reminder_is_found() {
        let order = |request: &str, actions: &[Action]| order_in_a_text(request, &actions.iter().filter_map(Does::of).collect::<Vec<_>>());
        // The model puts the whole rest into the text.
        let in_text = |rest: &str| order(&format!("remind me in an hour to {rest}"), &[cmd(&format!("reminder 60 {rest}"))]);
        for part in [
            "mute the sound",
            "set brightness to 40",
            "volume to 40",
            "put the volume at 40",
            "stop the music",
            "play music",
            "turn on do not disturb",
            "turn the wifi off",
            "turn off the screen",
            "dim the screen",
            "lock the screen",
            "keep the screen awake",
            "take a screenshot",
            "turn on battery saver",
            "open spotify",
            "use dark mode",
            "next wallpaper",
            "change the wallpaper",
            "turn on the night light",
            "hide the dock",
            "make the font bigger",
        ] {
            assert_eq!(in_text(&format!("stretch and {part}")).as_deref(), Some(part));
        }
        for rest in [
            "stretch and turn off the oven",
            "check the wifi and the dock",
            "eat and turn off the lights",
            "close the windows and lock the door",
            "book a table at the bar and go up to the dock",
            "close the bar and open the dock",
            "call the theme park and start the sound check",
            "buy soap and put up the wallpaper",
            "have a coffee and start writing",
            "fix the wifi and turn on the router",
            "change the battery and the screen",
            "paint the wall and change the screen",
            "make toast and put the headphones on",
            "call dad and change the bed sheets",
            "call dr. smith and bring the papers.",
        ] {
            assert_eq!(in_text(rest), None, "{rest}");
        }
        // What the plan leaves out is not even in the text.
        let away = cmd("reminder 60 stretch");
        for (request, part) in [
            ("Remind me in an hour to stretch. Mute the sound.", Some("Mute the sound")),
            ("remind me in an hour to stretch. Bring the mat.", Some("Bring the mat")),
            ("mute the sound and remind me in an hour to stretch", Some("mute the sound")),
            ("remind me to stretch, at 5 p.m. please. Thanks!", None),
            ("remind me in an hour to stretch, my back hurts", Some("my back hurts")),
            ("remind me in an hour to stretch, I forget it all the time", None),
            ("stretch and mute the sound", None),
        ] {
            assert_eq!(order(request, std::slice::from_ref(&away)).as_deref(), part, "{request}");
        }
        assert_eq!(order("remind me in an hour to stretch and mute the sound", &[away, cmd("audio output muted on")]), None);
    }

    /// Plans the model of 0.7.0 was sure of. The lists were tuned on them, so this
    /// shows that nothing got worse and not how good the rule is.
    #[test]
    fn wrong_plans_are_guesses_and_right_ones_stay_sure() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/everyday/tuning.tsv")).unwrap();
        let (mut right, mut warned, mut wrong, mut passed) = (0, Vec::new(), 0, Vec::new());
        for line in text.lines().filter(|line| !line.starts_with('#')) {
            let [_, is, "sure", request, plan] = line.split('\t').collect::<Vec<_>>()[..] else {
                continue;
            };
            let actions: Vec<Action> = serde_json::from_str(plan).unwrap();
            let guess = !left_over(request, &actions).is_empty();
            match is {
                "right" => right += 1,
                _ => wrong += 1,
            }
            if is == "right" && guess {
                warned.push(request);
            } else if is == "wrong" && !guess {
                passed.push(request);
            }
        }
        println!("{} of {right} right plans became a guess, {} of {wrong} wrong ones did not", warned.len(), passed.len());
        assert!(right > 150 && warned.len() * 20 <= right, "{warned:#?}");
        // The plan opens the menu of packages, which does no harm.
        assert!(wrong > 30 && passed.iter().all(|request| *request == "install the washing machine"), "{passed:#?}");
    }
}
