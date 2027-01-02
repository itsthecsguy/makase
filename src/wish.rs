//! Reads a wish about the look of the desktop by its words, in any order.
//!
//! A phrase fits from end to end, and nobody can write down all the ways to ask
//! for bigger letters. So what fits no phrase is read here: a thing, such as the
//! text, and a way, such as bigger. Every other word has to be one that says
//! nothing, such as "the" and "please". One word that is on no list, and there
//! is no answer. So "the text in my letter bigger", "bigger text at night" and
//! "bigger text in Firefox" are for the model.

/// Words that may stand beside any wish. What changes one is not here: "not",
/// "when", "only", "every", "last", "and", and "again". One step is not "a lot".
const IDLE: &str = "a an am the my your our this that these those it its is are be i im ive id ill me we us you u please pls plz thanks thank kindly just now \
    to of on in at for from with by as so would could can will should might may want wanna need wish prefer rather have has get give let make set put \
    turn switch go do use try bit little touch tad notch step slightly somewhat much way far too very really quite pretty super even some any one \
    here there ok okay hey hi ugh omg lol ow wow man dude bro yo um well yeah yes oh ah aah argh god because cause cuz since quick quickly \
    computer laptop pc machine holy crap shit damn jeez wtf thats thing things kind sort over rn bc asap time all whole entire been feels looks \
    seems fix adjust mind possible perhaps maybe must gimme lemme everyone hmm ahh alright morning she he wants";

/// What people give as a reason beside a wish. It is taken out first.
const REASONS: &[&str] = &[
    "the sun is out",
    "i am old",
    "im old",
    "i am an old man",
    "i am an old woman",
    "my eyes are tired",
    "my eyes are fried",
    "my eyes are sore",
    "my eyes are burning",
    "my eyes hurt",
    "my eyes",
    "my old eyes",
    "old eyes",
    "bad eyes",
    "its late",
    "it is late",
    "its so late",
    "its getting late",
    "it is getting late",
    "its night",
    "its midnight",
    "its sunny",
    "its evening",
    "its bedtime",
    "its annoying",
    "its distracting",
    "it is distracting",
    "it is annoying",
    "its ugly",
    "it distracts me",
    "it annoys me",
    "it bothers me",
    "its in the way",
    "im in class",
    "im in a meeting",
    "im at work",
    "im in bed",
    "im outside",
    "im in the sun",
    "im busy",
    "im working",
    "im presenting",
    "im reading",
    "im trying to work",
    "im trying to focus",
    "i am in a meeting",
    "i am on the telephone",
    "im on a call",
    "everyone is asleep",
    "everybody is asleep",
    "idc which",
    "i dont care which",
    "doesnt matter which",
    "for tonight",
    "tonight",
    "for the evening",
    "for the night",
    "for my eyes",
    "on my eyes",
    "is there",
    "are there",
    "do you have",
    "have you got",
    "would like",
    "should like",
    "id like",
    "if you can",
    "if you could",
    "if possible",
    "on the eyes",
    "at this hour",
    "at this time of night",
    "in the middle of the night",
    "for the day",
    "for daytime",
    "for a customer",
    "for a client",
    "in this sun",
    "in the sun",
    "the sun comes in",
    "with the sun in here",
    // What it should not come to. "Quieter but not silent" is quieter.
    "but only a little",
    "but only a bit",
    "but not silent",
    "but not muted",
    "but not off",
    "but not too much",
    "but not completely",
    "but not all the way",
    "but dont mute it",
    "but dont turn it off",
    "but dont kill it",
    // The rest of the screen is no part of a picture of one corner.
    "not the whole thing",
    "not the whole screen",
    "not the entire screen",
    "not the full screen",
    "not all of it",
    "not everything",
];

/// Words that go together, and the one word they are read as.
const TOGETHER: &[(&str, &str)] = &[
    ("dont want", "no"),
    ("dont need", "no"),
    ("dont like", "no"),
    ("do not want", "no"),
    ("do not need", "no"),
    ("do not like", "no"),
    ("dont wanna see", "no"),
    ("no more", "no"),
    ("no longer need", "no"),
    ("cant read", "bigger"),
    ("cannot read", "bigger"),
    ("barely read", "bigger"),
    ("cant see my screen", "brighter screen"),
    ("cant see the screen", "brighter screen"),
    ("rid of", "rid"),
    ("right now", "now"),
    ("sick of", "tired"),
    ("cant stand", "no"),
    ("cannot stand", "no"),
    ("any longer", ""),
    ("any more", ""),
    ("shut up", "silence"),
    ("all the way", "entirely"),
    ("as far as it goes", "entirely"),
    ("as much as possible", "entirely"),
    ("see through", "seethrough"),
    ("see thru", "seethrough"),
    ("top bar", "bar"),
    ("task bar", "bar"),
    ("status bar", "bar"),
    ("menu bar", "bar"),
    ("dark mode", "dark theme"),
    ("light mode", "light theme"),
    ("day mode", "light theme"),
    ("color scheme", "theme"),
    ("colour scheme", "theme"),
    ("color schemes", "themes"),
    ("colour schemes", "themes"),
    ("built in", "builtin"),
    ("new look", "another theme"),
    ("fresh look", "another theme"),
    ("different look", "another theme"),
    ("other look", "another theme"),
    ("another look", "another theme"),
    ("pop ups", "popups"),
    ("come back", "back"),
    ("came back", "back"),
    ("every kind of", ""),
    ("night light", "nightlight"),
    ("night shift", "nightlight"),
    // What people say who learn the language.
    ("more big", "bigger"),
    ("more large", "bigger"),
    ("more small", "smaller"),
    ("more low", "lower"),
    ("more high", "higher"),
    ("more loud", "louder"),
    ("more quiet", "quieter"),
    ("more dark", "darker"),
    ("more bright", "brighter"),
    ("more clear", "brighter"),
    ("more warm", "warmer"),
    ("more wide", "wider"),
    ("more thick", "thicker"),
    ("more thin", "thinner"),
    ("more round", "rounder"),
    ("as possible", "entirely"),
    ("as it goes", "entirely"),
    ("as it gets", "entirely"),
    ("as it can", "entirely"),
    ("as you can", "entirely"),
    // "A shut down" is the same as "off", and "put in order" no switch.
    ("right down", "down"),
    ("right up", "up"),
    ("it can", "may"),
    ("bose", ""),
    ("jbl", ""),
    ("sony", ""),
    ("hearing aids", "headphones"),
    ("ear phones", "headphones"),
    ("ear buds", "headphones"),
    ("sound card", "interface"),
    ("big screen tv", "tv"),
    ("theme that is", "theme"),
    ("theme thats", "theme"),
];

/// "Less bright" and "not so bright" are darker, and "too bright" asks for the same.
const OTHER_WAY: &[(&str, &str)] = &[
    ("bright", "darker"),
    ("brighter", "darker"),
    ("light", "darker"),
    ("harsh", "darker"),
    ("strong", "darker"),
    ("high", "lower"),
    ("low", "higher"),
    ("loud", "quieter"),
    ("noisy", "quieter"),
    ("quiet", "louder"),
    ("faint", "louder"),
    ("dark", "brighter"),
    ("dim", "brighter"),
    ("big", "smaller"),
    ("large", "smaller"),
    ("huge", "smaller"),
    ("massive", "smaller"),
    ("enormous", "smaller"),
    ("gigantic", "smaller"),
    ("small", "bigger"),
    ("tiny", "bigger"),
    ("microscopic", "bigger"),
    ("little", "bigger"),
    ("wide", "smaller"),
    ("narrow", "bigger"),
    ("tight", "bigger"),
    ("thick", "thinner"),
    ("fat", "thinner"),
    ("thin", "thicker"),
    ("blue", "warmer"),
    ("bluish", "warmer"),
    ("cold", "warmer"),
    ("orange", "cooler"),
    ("yellow", "cooler"),
    ("yellowish", "cooler"),
    ("warm", "cooler"),
    ("red", "cooler"),
    ("reddish", "cooler"),
    ("transparent", "solid"),
    ("seethrough", "solid"),
];

const TEXT: &str = "text texts font fonts fontsize textsize letters lettering writing words print characters";
const BIGGER: &str = "bigger larger big large readable legible";
const SMALLER: &str = "smaller small tiny tinier";
const MORE: &str = "up increase raise boost bump enlarge grow magnify zoom scale blow crank higher + ++ expand embiggen";
const LESS: &str = "down decrease reduce lower shrink drop knock less cut";
/// The light of the screen, by a word that can be nothing else.
const LUM: &str = "brightness backlight";
const SCREEN: &str = "screen display monitor";
const OFF: &str = "off no remove rid kill lose drop hide without disable away ditch out stop delete skip gone none";
const ON: &str = "on back show enable bring restore return";
const WINDOWS: &str = "windows window";
const THEME: &str = "theme themes look style skin colors colours palette appearance";
const ALL: &str = "everything all desktop";
const ANOTHER: &str = "another other new different change swap shuffle random next surprise replace rotate cycle refresh else boring ugly awful hideous tired bored hate";
const ROUND: &str = "round rounded rounding rounder soft softer curved";
const SQUARE: &str = "square sharp pointy straight squared sharper";
const CORNERS: &str = "corner corners edges";
const ALERTS: &str = "notification notifications popup popups alert alerts toasts banners distractions distraction interruptions pings notifs";
const QUIET: &str = "off no stop mute silence hush shush block hide pause hold disable suppress snooze quiet silent kill";
const GAPS: &str = "gap gaps";
const SPACE: &str = "space spaces spacing room padding margin margins gap gaps";
const BETWEEN: &str = "between around empty extra wasted";
const CLEAR: &str = "transparent seethrough translucent transparency";
const SOLID: &str = "solid opaque";

/// True for a word that may stand beside any wish and changes none.
pub fn is_idle(word: &str) -> bool {
    crate::request::in_list(IDLE, word)
}

const SOUND: &str = "volume sound audio speakers headphones";
const LOUDER: &str = "louder higher up raise increase boost crank pump";
/// Where the sound can come from.
const OUTS: &str = "headphones headphone headset earphones earphone earbuds airpods earpods buds speakers speaker tv telly television hdmi soundbar interface dac output";
/// What says that it should come from another one, or comes from the wrong one.
const ROUTE: &str = "through thru via from out to instead swap switch change route send move comes coming come playing back wrong not";
const HEARD: &str = "sound audio music it film movie video everything";
const NOISE: &str = "noise noises ringing beeping beep racket buzzing din ringtone";
const MESSAGES: &str = "messages message msgs banners bubbles popup popups";
const TAKE: &str = "take taking screenshot screengrab ss snap snapshot grab capture shot save";
const PICTURE: &str = "picture pic photo image screenshot screengrab ss snapshot shot";
const FILM: &str = "record recording film filming video movie clip capture";
const QUIETER: &str = "quieter lower down decrease reduce softer less";
const MIC: &str = "microphone mic";
const MUSIC: &str = "music song track";

/// A card, and what a wish for it has: a word of each list in the first part.
/// It may have any of the words in the second part too.
struct Rule {
    id: &'static str,
    has: &'static [&'static [&'static str]],
    may: &'static [&'static str],
}

const fn rule(id: &'static str, has: &'static [&'static [&'static str]], may: &'static [&'static str]) -> Rule {
    Rule { id, has, may }
}

const PLACES: &str = "screen display desktop";
const UP_DOWN: &str = "size sizes level";

#[rustfmt::skip]
const RULES: &[Rule] = &[
    rule("text.bigger", &[&[TEXT], &[BIGGER, MORE]], &[PLACES, UP_DOWN, ALL, "read easier more again everywhere"]),
    rule("text.smaller", &[&[TEXT], &[SMALLER, LESS]], &[PLACES, UP_DOWN]),
    rule("light.up", &[&[SCREEN, LUM], &["brighter brighten lighten bright lighter"]], &["up more picture image light"]),
    rule("light.up", &[&[LUM], &[MORE, "more"]], &[SCREEN, UP_DOWN]),
    rule("light.up", &[&["light"], &["more"], &[SCREEN]], &[]),
    rule("light.up", &[&["brighter", "brighten"]], &["up", "crank more"]),
    rule("light.down", &[&[SCREEN, LUM], &["darker darken dim dimmer"]], &["down picture image light"]),
    rule("light.down", &[&[LUM], &[LESS]], &[SCREEN, UP_DOWN]),
    rule("light.down", &[&["light"], &["less"], &[SCREEN]], &[]),
    rule("light.down", &[&["darker", "dim dimmer"]], &["down"]),
    rule("light.set=1", &[&[SCREEN, LUM], &["darker darken dim dimmer", LESS], &["entirely"]], &[]),
    rule("light.set=1", &[&["dimmest darkest"], &[SCREEN, LUM, "setting"]], &[LUM, SCREEN, "level"]),
    rule("light.set=1", &[&["lowest minimum"], &[LUM]], &[SCREEN, UP_DOWN, "setting"]),
    rule("light.set=100", &[&[SCREEN, LUM], &["brighter bright brighten", MORE], &["entirely"]], &[]),
    rule("light.set=100", &[&["brightest"], &[SCREEN, LUM, "setting"]], &[LUM, "level"]),
    rule("light.set=100", &[&["highest maximum max"], &[LUM]], &[SCREEN, UP_DOWN, "setting"]),
    rule("night.on", &[&["blue"], &["less reduce cut kill down remove no rid off block lower tone without"]], &[SCREEN, "light"]),
    rule("night.on", &[&["warm warmer amber"], &[SCREEN, "color colour colors colours tint tone light tones"]], &[SCREEN, "more"]),
    rule("night.on", &[&["nightlight", "redshift"], &["on enable start"]], &[]),
    rule("night.off", &[&["orange yellow yellowish warm red reddish amber"], &["tint filter glow tone shade"], &[OFF]], &[SCREEN, "color colour light"]),
    rule("night.off", &[&["cooler colder normal regular ordinary usual original"], &[SCREEN, "colors colours color colour"]], &[SCREEN, "back bring restore"]),
    rule("night.off", &[&["nightlight", "redshift"], &[OFF, "end"]], &[]),
    rule("night.off", &[&["orange"], &["thing"], &[OFF]], &[SCREEN, "light"]),
    rule("theme.dark", &[&["dark darker"], &[THEME, ALL]], &[PLACES, "back bring change"]),
    rule("theme.light", &[&["light lighter"], &[THEME]], &[ALL, PLACES, "back bring change"]),
    rule("theme.light", &[&["bright brighter"], &["theme themes look"]], &[ALL, PLACES, "back bring change"]),
    rule("theme.light", &[&["light lighter"], &["everything desktop"]], &[PLACES, "back"]),
    rule("theme.light", &[&["dark"], &["theme"], &["off no without"]], &[]),
    rule("theme.dark", &[&["light bright"], &["theme"], &["off no without"]], &[]),
    rule("theme.any", &[&["theme themes skin look"], &[ANOTHER]], &[PLACES, ALL, "no up pick choose something out see show"]),
    rule("theme.pick", &[&["colors colours"], &["no others other another different new tired bored hate ugly awful"]], &["no show see pick choose look", ALL]),
    rule("theme.dark", &[&["light bright white"], &[THEME], &["burning burns hurts hurting hurt blinding blinds killing kills"]], &["eyes stop"]),
    rule("theme.any", &[&["surprise"], &["theme themes look"]], &["another new different"]),
    rule("wall.next", &[&["wallpaper wallpapers background backgrounds"], &[ANOTHER]], &["desktop picture image photo no up pick something behind windows"]),
    rule("wall.next", &[&["picture image photo"], &["behind back background desktop"], &["another other new different next random change"]], &["windows up no 1"]),
    rule("gaps.off", &[&[GAPS], &[OFF]], &[WINDOWS, BETWEEN]),
    rule("gaps.off", &[&[SPACE], &[OFF], &["windows"]], &[BETWEEN]),
    rule("gaps.on", &[&[GAPS], &[ON]], &[WINDOWS, "between around"]),
    rule("gaps.wider", &[&[GAPS], &[BIGGER, MORE, "wider more"]], &[WINDOWS, UP_DOWN, "around"]),
    rule("gaps.apart", &[&[SPACE], &[BIGGER, MORE, "wider more"], &["windows"], &["between"]], &[UP_DOWN]),
    rule("gaps.narrower", &[&[GAPS], &[SMALLER, LESS, "narrower tighter"]], &[WINDOWS, UP_DOWN, "around"]),
    rule("gaps.closer", &[&[SPACE], &[SMALLER, LESS, "narrower tighter"], &["windows"], &["between"]], &[UP_DOWN]),
    rule("borders.off", &[&["border borders"], &[OFF]], &[WINDOWS, "around"]),
    rule("borders.off", &[&["outline outlines frame frames lines"], &[OFF], &["windows"]], &["around colored coloured border borders"]),
    rule("borders.on", &[&["border borders"], &[ON]], &[WINDOWS, "around"]),
    rule("borders.thick", &[&["border borders"], &["thicker thick wider fatter bolder", BIGGER]], &[WINDOWS, "around see"]),
    rule("borders.thin", &[&["border borders"], &["thinner thin narrower slimmer", SMALLER]], &[WINDOWS, "around"]),
    rule("corners.sharp", &[&[SQUARE], &[CORNERS, "windows"]], &[WINDOWS]),
    rule("corners.sharp", &[&[ROUND], &[CORNERS, "rounding"], &[OFF]], &[WINDOWS]),
    rule("corners.sharp", &[&["corner", "corners"], &["off"]], &[]),
    rule("corners.round", &[&[ROUND], &[CORNERS, "windows"]], &[WINDOWS]),
    rule("glass.on", &[&[CLEAR], &["windows"]], &["on more"]),
    rule("glass.off", &[&[SOLID], &["windows"]], &["more"]),
    rule("glass.off", &[&[CLEAR], &["windows"], &[OFF, "less"]], &[]),
    rule("motion.off", &[&["animation animations"], &[OFF, "less"]], &["window windows desktop"]),
    rule("motion.on", &[&["animation animations"], &[ON]], &["window windows desktop"]),
    rule("bar.hide", &[&["bar topbar taskbar waybar"], &[OFF]], &[PLACES, "top"]),
    rule("bar.show", &[&["bar topbar taskbar waybar"], &[ON]], &["visible"]),
    rule("bar.show", &[&["clock"], &["top"], &["back"]], &["bring"]),
    rule("dock.hide", &[&["dock"], &["hide away gone out"]], &[PLACES, "itself automatically auto"]),
    rule("dock.off", &[&["dock"], &["off no remove rid kill lose drop without disable ditch stop delete none"]], &[]),
    rule("dock.show", &[&["dock"], &[ON]], &["visible always"]),
    rule("sound.up", &[&[SOUND, MUSIC], &[LOUDER]], &["more"]),
    rule("sound.up", &[&["volume sound"], &["more"]], &[]),
    rule("sound.down", &[&[SOUND, MUSIC], &[QUIETER]], &[]),
    rule("sound.up", &[&["louder"]], &[]),
    rule("sound.down", &[&["quieter"]], &[]),
    rule("sound.set=100", &[&["loud loudest louder"], &["entirely"]], &[SOUND, MUSIC]),
    rule("sound.set=100", &[&["volume sound"], &["max maximum highest loudest"]], &["level"]),
    rule("sound.mute", &[&["sound audio speakers"], &["off without no away"]], &["take"]),
    rule("sound.unmute", &[&["mute"], &["off remove quit stop end undo lift without no cancel leave"]], &[SOUND, "take"]),
    rule("mic.mute", &[&[MIC], &["off mute silence silent"]], &[]),
    rule("mic.unmute", &[&[MIC], &["on unmute"]], &["back"]),
    rule("media.pause", &[&["music song playback"], &["pause stop halt hold"]], &["playing"]),
    rule("media.next", &[&["song track"], &["next skip following"]], &[]),
    rule("media.prev", &[&["song track"], &["previous before earlier last"]], &["again back play hear listen"]),
    rule("power.fast", &[&["performance speed"], &["max maximum full high highest top"]], &["mode profile power"]),
    rule("power.save", &[&["battery power energy"], &["save saver saving preserve spare"]], &["mode profile"]),
    rule("power.balanced", &[&["balanced"], &["power mode profile performance"]], &[]),
    rule("awake.on", &[&[SCREEN], &["keeps"], &["black dark blank asleep dimming sleeping locking off"]], &["going turning falling after few minutes stop itself"]),
    rule("record.start", &[&["record recording filming film"], &[SCREEN]], &["video sound audio voice start"]),
    rule("record.start", &[&["video movie"], &["of"], &[SCREEN]], &["sound audio voice start record film"]),
    rule("dictation", &[&["voice"], &["type write typing writing"]], &["words text"]),
    // How a screen is that gives too much light.
    rule("light.down", &[&["glaring blinding blinds burning torch glare harsh blazing searing"], &[SCREEN, "bright"]], &["eyes light 1 2 3 4 11 12 am"]),
    rule("light.down", &[&[SCREEN], &["softer gentler easier"]], &[]),
    rule("light.down", &[&[SCREEN], &["down"]], &[]),
    rule("light.set=70", &[&[LUM], &["normal usual regular"]], &["back level bring restore reset return"]),
    rule("light.set=50", &[&[LUM], &["middle medium average moderate"]], &["level"]),
    rule("light.set=100", &[&["full max maximum"], &["light", LUM]], &[SCREEN]),
    rule("sound.set=50", &[&["volume sound"], &["normal usual regular middle medium average moderate"]], &["back level bring restore reset return"]),
    rule("sound.set=100", &[&[SOUND, MUSIC, "everything it"], &["max maximum maxed 11 eleven blast loudest"]], &["up out full"]),
    rule("sound.set=100", &[&["full"], &["blast"]], &[SOUND, MUSIC, "play"]),
    rule("sound.down", &[&[SOUND, MUSIC], &["whisper"]], &["down"]),
    rule("sound.down", &[&[MUSIC], &["quiet quietly softly low"]], &["but"]),
    rule("sound.mute", &[&[NOISE], &["stop quiet silence shut kill end hush shush off mute"]], &["up making whatever going"]),
    rule("panel.sound", &[&[HEARD], &[OUTS], &[ROUTE]], &["wrong still hear talking play playing place monitor big usb external internal builtin"]),
    rule("panel.sound", &[&["sound audio"], &["wrong"]], &["place thing device speaker speakers out from coming comes going playing"]),
    rule("panel.sound", &[&["sound audio"], &["comes coming"], &["computer laptop monitor"]], &["still out wrong not back"]),
    rule("panel.sound", &[&["switch swap use change"], &[OUTS, "output"]], &["to not instead back other another big usb external internal builtin monitor sound audio"]),
    rule("panel.sound", &[&["stop"], &["using"], &[OUTS, MIC]], &["sound audio"]),
    rule("panel.sound", &[&[MIC, "input"], &["use using switch swap change pick choose select"], &["usb headset headphones webcam external builtin internal another other different instead pick choose change"]], &["to not 1"]),
    rule("media.play", &[&[MUSIC, "tunes"], &["play start resume going on"]], &["background again"]),
    rule("media.prev", &[&["song track one 1"], &["before previous"]], &["back again play not good great was liked"]),
    rule("media.next", &[&["song track tune"], &["jump hate sucks dreadful awful terrible rubbish trash no"]], &["over next skip"]),
    rule("media.start", &[&["song track tune"], &["again more"], &["hear play listen"]], &["once 1"]),
    rule("night.on", &[&["warmer"]], &["light more"]),
    rule("night.on", &[&["blue"], &["out away"], &[SCREEN]], &["take"]),
    rule("night.on", &[&["evening night warm"], &["light tint"], &["on"]], &["warm"]),
    rule("night.off", &[&["cooler"]], &["light more"]),
    rule("night.off", &[&["orange yellow yellowish red reddish amber"], &["off out away"], &[SCREEN]], &["take"]),
    rule("night.off", &[&["night evening"], &["thing tint warm orange"], &["off remove stop end rid away out"]], &["light"]),
    rule("theme.dark", &[&["dark darker"], &["one 1 version"]], &["back again looking", THEME]),
    rule("theme.light", &[&["light lighter"], &["one 1 version"]], &["back again looking", THEME]),
    rule("theme.dark", &[&["dark darker"], &["looking"]], &[ALL, THEME, "like black version"]),
    rule("theme.dark", &[&["dark darker"], &["something"], &[THEME]], &[PLACES]),
    rule("theme.light", &[&["light lighter"], &["something"], &[THEME]], &[PLACES]),
    rule("theme.pick", &[&["cheerful calmer calm nicer prettier warmer fresher colorful colourful"], &[THEME, "computer laptop desktop"]], &["something more"]),
    rule("wall.pick", &[&["wallpaper wallpapers background backgrounds"], &["pick choose select browse"]], &["different another other new own diff picture"]),
    rule("night.off", &[&["orange yellow yellowish reddish"], &["strange weird odd wrong funny"], &["color colour colors colours tint", SCREEN]], &[]),
    rule("glass.off", &[&["through"], &["see"], &["stop no"], &["window windows editor terminal browser"]], &["wallpaper background desktop"]),
    rule("record.stop", &[&["filming recording"], &["finished done enough"]], &["stop"]),
    rule("pick.color", &[&["color colour"], &["pick grab sample"], &["picture photo image page window", SCREEN]], &["off out"]),
    rule("font.pick", &[&["font fonts letter lettering typeface"], &["ugly hate hideous awful type"]], &["different other another new change pick choose swap"]),
    rule("panel.calendar", &[&["clock"], &["show see up bring big"]], &["where"]),
    rule("power.save", &[&["battery"], &["last longer stretch"]], &["make longer almost nearly empty low dying"]),
    rule("awake.on", &[&[SCREEN, "it computer laptop pc"], &["stop prevent no dont never"], &["black blank blanking dark off asleep sleep sleeping dimming"], &["going go goes turning falling fall blanking dimming sleeping"]], &["let to from few couple five 5 10 minutes mins every itself"]),
    rule("awake.on", &[&["dont never"], &["let"], &["sleep asleep blank"]], &["go fall to"]),
    rule("awake.off", &[&["let may allow"], &["sleep sleeping"], &["again normal normally usual"]], &["like as"]),
    rule("record.start", &[&[FILM], &["screen display doing happening"]], &["what whats of im how this works start"]),
    rule("record.start", &[&["record"], &["this it"]], &[]),
    rule("shot.area", &[&[PICTURE], &["part bit piece corner section area region"], &[SCREEN, "just only this screenshot ss"]], &["take select snap of 1 top bottom left right upper lower middle"]),
    rule("shot.window", &[&[TAKE], &[PICTURE], &["window"]], &["just only of 1"]),
    rule("shot.screen", &[&[TAKE], &[PICTURE], &[SCREEN]], &["what whats of"]),
    rule("read.text", &[&["grab copy extract"], &["text words writing"], &["picture image photo", SCREEN]], &["out off bit part"]),
    rule("keylight.off", &[&["keyboard keys"], &["light lights backlight lighting glow"], &["off no without stop"]], &[]),
    rule("keylight.up", &[&["keyboard keys"], &["light lights backlight lighting glow"], &["up brighter more"]], &["evening night"]),
    rule("keylight.on", &[&["keyboard keys"], &["light lights backlight lighting glow lit illuminate"], &["on glow lit light illuminate"]], &["evening night up brighter more"]),
    rule("keylight.up", &[&["keyboard keys"], &["brighter brighten"]], &["light lights"]),
    rule("bt.off", &[&["bluetooth bt"], &[OFF]], &[]),
    rule("bt.on", &[&["bluetooth bt"], &["on enable start"]], &[]),
    rule("panel.bluetooth", &[&["bluetooth bt"], &[OUTS, "keyboard mouse controller gamepad"], &["on connect pair need want hook use"]], &["up to for"]),
    rule("panel.bluetooth", &[&["connect disconnect pair unpair reconnect"], &[OUTS, "controller gamepad"]], &["from bluetooth"]),
    // A slip makes "of" out of "off".
    rule("wifi.restart", &[&["wifi internet wireless"], &["off of"], &["on"], &["again then back and n"]], &["straight is stuck broken slow stopped working"]),
    rule("bluetooth.restart", &[&["bluetooth bt"], &["off of"], &["on"], &["again then back and n"]], &["straight is stuck broken slow stopped working"]),
    rule("sound.restart", &[&["sound audio"], &["off of"], &["on"], &["again then back and n"]], &["straight is stuck broken slow stopped working"]),
    rule("quiet.on", &[&[MESSAGES], &["popping appearing covering blocking"], &["stop no keep keeps block"]], &["up in corner game video them em window"]),
    rule("quiet.on", &[&["stop"], &["pinging notifying"]], &[]),
    rule("quiet.on", &[&[ALERTS], &["shut"]], &["up"]),
    rule("quiet.off", &[&[MESSAGES, ALERTS], &["let allow have come"], &["back through thru again in"]], &["can may"]),
    rule("quiet.on", &[&[ALERTS], &[QUIET]], &["moment while see any showing sending giving"]),
    rule("quiet.off", &[&[ALERTS], &["on back resume allow unmute enable unblock"]], &["through in"]),
    rule("shot.any", &[&["screenshot screengrab"]], &["take grab snap"]),
    rule("shot.area", &[&["screenshot grab capture snip"], &["part piece area region section corner selection"]], &["take select only of top bottom left right upper lower middle", SCREEN]),
    rule("shot.screen", &[&["screenshot"], &["everything", SCREEN]], &["take grab capture"]),
];

/// The card with its value, such as `light.set=100`. `words` are as
/// `phrase::plain` gives them, with the short forms of a chat written out.
pub fn read(words: &[&str]) -> Option<&'static str> {
    if words.len() > MOST {
        return None;
    }
    if let Some(found) = asks_which(words)
        .or_else(|| said(words))
        .or_else(|| and_not_the_other(words))
        .or_else(|| falls_asleep(words))
    {
        return Some(found);
    }
    // "Night light off again I need to judge the colors", and "the sun is in my
    // eyes give me the light one". Nothing is between the two in a chat.
    let why = |at: &usize| says_why(&words[*at..]) || words.len() > at + 2 && words.ends_with(&["at", "night"]) && says_why(&words[*at..words.len() - 2]);
    // "The headphones don't work, turn Bluetooth off and back on", and "the Wi-Fi is so
    // slow, turn it off and on", which names it in front.
    if let Some(at) = words.iter().position(|word| ["turn", "switch"].contains(word)).filter(|at| (2..8).contains(at)) {
        let things: Vec<&str> = words[..at].iter().filter(|word| has_word("wifi internet bluetooth sound audio", word)).copied().collect();
        let named = |word: &&'_ str| if *word == "it" && things.len() == 1 { things[0].to_string() } else { word.to_string() };
        let named: Vec<String> = words[at..].iter().map(named).collect();
        let asks = words[..at].iter().any(|word| has_word("when if every after until before then and", word)) || is_question(words);
        if let Some(found @ ("wifi.restart" | "bluetooth.restart" | "sound.restart")) = said(&named.iter().map(String::as_str).collect::<Vec<_>>()).filter(|_| !asks) {
            return Some(found);
        }
    }
    if let ["its" | "it", slow @ .., "restart" | "reboot", "it" | "this"] = words {
        return (slow.contains(&"slow")
            && slow
                .iter()
                .all(|word| ["is", "so", "too", "very", "really", "slow", "again", "and", "please"].contains(word)))
        .then_some("restart");
    }
    // Only a computer that is slow gets restarted for it.
    if let ["restart" | "reboot", "it" | "this", rest @ ..] = words {
        return (rest.contains(&"slow") && says_why(rest)).then_some("restart");
    }
    let order = (2..words.len()).rev().filter(why).find_map(|at| said(&words[..at]));
    order.or_else(|| {
        (2..words.len())
            .filter(|at| tells(&words[..*at], words[*at]))
            .find_map(|at| said(&words[at + usize::from(["and", "but", "so"].contains(&words[at]))..]))
    })
}

/// "Everything dark and not white" and "quieter, not louder". What is behind the "not"
/// is the other way, so it says the same once more.
fn and_not_the_other(words: &[&str]) -> Option<&'static str> {
    const OTHERS: &[(&str, &str)] = &[
        ("theme.dark", "white light lighter bright brighter"),
        ("theme.light", "dark darker black"),
        ("light.up", "dark darker dim dimmer"),
        ("light.down", "bright brighter"),
        ("night.on", "blue bluish cold"),
        ("night.off", "orange yellow red warm"),
        ("sound.up", "quiet quieter"),
        ("sound.down", "loud louder"),
        ("text.bigger", "small smaller tiny"),
        ("text.smaller", "big bigger huge"),
    ];
    let at = words.iter().position(|word| ["not", "instead", "rather"].contains(word)).filter(|at| *at > 0)?;
    let (order, other) = (&words[..at], &words[at + 1..]);
    let other = match (words[at], other) {
        ("not", other) | ("instead", ["of", other @ ..]) | ("rather", ["than", other @ ..]) => other,
        _ => return None,
    };
    let order = order.strip_suffix(&["and"]).unwrap_or(order);
    let found = said(order).or_else(|| {
        // "Everything black" is a dark desktop.
        let dark = order.iter().any(|word| ["black", "dark"].contains(word))
            && order
                .iter()
                .all(|word| ["black", "dark", "theme", "everything", "background", "screen"].contains(word) || has_word(IDLE, word));
        dark.then_some("theme.dark")
    })?;
    let found = if found == "theme.black" { "theme.dark" } else { found };
    let (_, ways) = OTHERS.iter().find(|(card, _)| *card == found)?;
    let names = |list: &str| other.iter().any(|word| has_word(list, word));
    (names(ways)
        && other
            .iter()
            .all(|word| [*ways, IDLE, THEME, "stuff one theme background like"].iter().any(|list| has_word(list, word))))
    .then_some(found)
}

/// "This thing went to sleep again, stop it from doing that" and "the screen shouldn't
/// go off during the film". What it does, and that it should not.
fn falls_asleep(words: &[&str]) -> Option<&'static str> {
    const WHAT: &str = "screen display monitor computer laptop pc machine thing it this";
    const SLEEPS: &str = "sleep asleep sleeping sleeps black blank blanks dims dimming dark locks locking off";
    const DOES: &str = "go goes going went gone turn turns turning turned fall falls falling fell get gets getting switch switches switching switched shut shuts shutting locking";
    const STOP: &str = "stop prevent shouldnt dont quit";
    const MAY: &str = "again always keeps keep constantly while during film movie video show match game lecture presentation reading watching cooking download downloads downloading from doing that happen happening \
        want like hate out itself own by every few minutes after second seconds not should so often";
    let has = |list: &str| words.iter().any(|word| has_word(list, word));
    let known = |word: &&str| [WHAT, SLEEPS, DOES, STOP, MAY, IDLE].iter().any(|list| has_word(list, word));
    // "It" alone goes black, falls asleep or locks, and a lamp goes off.
    let is_screen = has("screen display monitor computer laptop pc machine") || !has("off dark") && has("it this its");
    let does = has(DOES) || has("dims dimming locks locking blanks sleeps sleeping");
    let first = words.iter().position(|word| has_word(SLEEPS, word))?;
    // "Stop it, go to sleep" and "turn the screen off and don't ask again" want it.
    let wants = matches!(words[0], "go" | "put" | "turn" | "switch" | "shut" | "lock" | "let" | "dont" | "never") || words[..first].ends_with(&["please", "go", "to"]);
    (is_screen && does && has(STOP) && !wants && words.len() > 3 && words.len() < 18 && words.iter().all(known)).then_some("awake.on")
}

/// The most words a wish has with its reason.
const MOST: usize = 24;

/// What makes more of a sentence than a reason: a time, a condition, an
/// exception or a second order. So do words for a way, such as "down".
const MORE_THAN_WHY: &str = "when whenever if once until till unless except but only never not dont always every after before then again instead or and \
    without at later tomorrow tonight on off up down bigger smaller louder quieter brighter darker turn switch make put set change open close start stop \
    play pause mute unmute hide let lock shut restart give get use keep skip remind tell in by wrong mean meant mind actually wait leave music song songs";

/// True for the words behind a wish that only say why: "it looks weird now",
/// "my eyes are tired", "for the demo", "so I can show my teacher".
fn says_why(words: &[&str]) -> bool {
    const WHOSE: &[&str] = &["my", "the", "someone", "somebody", "everyone", "everybody", "people", "this"];
    const STATES: &[&str] = &["is", "are", "has", "have", "keeps", "hurt", "hurts", "s"];
    const DOES: &[&str] = &[
        "need", "want", "am", "cant", "cannot", "can", "have", "hate", "gotta", "wanna", "will", "would", "always", "keeps",
    ];
    const DOING: &[&str] = &[
        "recording",
        "presenting",
        "studying",
        "working",
        "reading",
        "watching",
        "gaming",
        "playing",
        "sleeping",
        "writing",
        "filming",
        "streaming",
        "teaching",
        "heading",
        "leaving",
        "trying",
        "travelling",
        "traveling",
        "driving",
        "cooking",
        "revising",
    ];
    const FOR: &str =
        "a an my the our this next demo meeting presentation lecture class call video shot recording stream game movie film bug report training photo poster teacher mum \
        mom dad sister brother kids client boss him her them me moment now session exam talk lesson clean work screenshot";
    // "You can't see anything on the projector" has no way in it, only a place.
    let is_place = |words: &[&str], at: usize| {
        ["on", "in"].contains(&words[at])
            && words
                .get(at + 1)
                .is_some_and(|next| ["the", "my", "this", "that", "a", "it", "here", "there"].contains(next))
    };
    let more = |words: &[&str]| (0..words.len()).any(|at| has_word(MORE_THAN_WHY, words[at]) && !is_place(words, at));
    // "Make it 40" and "it 40" name a value. "It's 11" and "I'm on 9%" do not.
    let is_value = |at: usize| words[at].starts_with(|c: char| c.is_ascii_digit()) && !["its", "im", "the", "on"].contains(&words[at.saturating_sub(1)]);
    if (0..words.len()).any(is_value) {
        return false;
    }
    match words {
        // "So I can show it to mum".
        ["so", "i" | "he" | "she" | "we" | "they" | "my", rest @ ..] | ["because" | "cause" | "cos" | "cuz" | "coz" | "since" | "as", rest @ ..] => rest.len() > 1 && !more(rest),
        ["to", "show", rest @ ..] => !rest.is_empty() && !more(rest),
        ["for", rest @ ..] => !rest.is_empty() && rest.iter().all(|word| crate::request::in_list(FOR, word)),
        // "It is" and "I'm" start a sentence. "The song I like" does not end at "I".
        ["it" | "its" | "im" | "ive" | "id" | "ill" | "hes" | "shes" | "were" | "theyre" | "theres" | "someones" | "somebodys" | "cant" | "cannot", rest @ ..] => {
            !rest.is_empty() && !more(rest)
        }
        ["i" | "he" | "she" | "we" | "they" | "you" | "nobody", does, rest @ ..] => DOES.contains(does) && !rest.is_empty() && !more(rest),
        ["while", "i" | "im" | "we" | "were", rest @ ..] => !rest.is_empty() && !more(rest),
        ["need" | "needs", rest @ ..] => rest.len() > 1 && !more(rest),
        [whose, rest @ ..] if WHOSE.contains(whose) => rest.len() > 1 && rest.iter().take(3).any(|word| STATES.contains(word)) && !more(rest),
        [doing, rest @ ..] => DOING.contains(doing) && !more(rest),
        [] => false,
    }
}

/// True for words in front of a wish that only say how things are, when the next
/// one starts the wish.
fn tells(before: &[&str], next: &str) -> bool {
    const ORDERS: &[&str] = &[
        "make", "turn", "switch", "put", "give", "gimme", "set", "can", "could", "please", "show", "hide", "stop", "let", "get", "change", "dim", "take", "record", "mute",
        "pause", "hold", "and", "but", "so",
    ];
    let more = before
        .iter()
        .any(|word| MORE_THAN_WHY.split_whitespace().any(|one| one == *word && !["up", "in", "at", "on", "only"].contains(&one)));
    let starts = ["its", "it", "im", "i", "my", "the", "this", "theres", "ive", "these"].contains(&before[0]);
    // "The lights and Bluetooth off" tells nothing.
    const SAYS: &[&str] = &[
        "is", "are", "its", "im", "theres", "ive", "has", "have", "keeps", "keep", "cant", "cannot", "hurt", "hurts", "need", "went", "looks",
    ];
    let says = before.iter().any(|word| SAYS.contains(word));
    ORDERS.contains(&next) && starts && says && !more && !["to", "i", "can", "you", "the", "a", "my"].contains(&before[before.len() - 1])
}

/// "Which mic is it using", "what output am I on", "what color is that, I need the
/// hex" and "what's that tune". A question, and a card shows the answer.
fn asks_which(words: &[&str]) -> Option<&'static str> {
    const IS: &str = "which what whats is are it this that the my i am im do does you we in on for of to right now currently please need know";
    const ABOUT: &[(&str, &str, &str)] = &[
        (
            "panel.sound",
            "mic microphone input output speaker speakers headphones headset",
            "using used use uses sound audio coming going playing picked selected active or device where out from computer laptop",
        ),
        ("pick.color", "hex", "color colour code button point pixel exact screen"),
        ("media.what", "tune song track", "music playing name called band by"),
    ];
    let has = |list: &str, word: &str| crate::request::in_list(list, word);
    if asks_about_a_timer(words) {
        return Some("reminders.show");
    }
    if !words.iter().take(2).any(|word| ["which", "what", "whats"].contains(word)) {
        return None;
    }
    let asks = |(_, thing, may): &&(&str, &str, &str)| words.iter().any(|word| has(thing, word)) && words.iter().all(|word| has(IS, word) || has(thing, word) || has(may, word));
    ABOUT.iter().find(asks).map(|(id, ..)| *id)
}

/// "How long left on the pasta", "how much longer do the eggs need" and "what
/// reminders have I got". The list says how long each one still has.
fn asks_about_a_timer(words: &[&str]) -> bool {
    const KNOWN: &str =
        "how much long longer time left is are on the that this my do does did have has got need needs what whats which was at still remaining until till for i timer timers \
        reminder reminders alarm alarms countdown there of in set running going it to go now ok hey";
    // One that is set for food is called by it.
    const COOKED: &str = "egg eggs pasta pizza rice potato potatoes bread cake noodles tea roast chicken cookies biscuits oven nap break laundry washing soup beans pie";
    let has = |list: &str, word: &str| crate::request::in_list(list, word);
    let any = |list: &[&str]| words.iter().any(|word| list.contains(word));
    let named = any(&["timer", "timers", "reminder", "reminders", "alarm", "alarms", "countdown"]);
    let food = words.iter().any(|word| has(COOKED, word));
    let how_long = matches!(words, ["how", "long" | "much", ..]) && any(&["left", "need", "needs", "have", "has", "remaining", "until", "till", "longer"]);
    let which = words.iter().take(2).any(|word| ["what", "whats", "which"].contains(word)) && named && (any(&["have", "got", "set", "running", "are", "on"]) || any(&["at"]));
    let only_left = matches!(words, ["how", "long", "left"] | ["how", "long", "is", "left"] | ["how", "much", "time", "is", "left"]);
    let known = words.iter().all(|word| has(KNOWN, word) || has(COOKED, word));
    known && (only_left || which || how_long && (named || food))
}

/// The card for words that are a wish and nothing else.
fn said(words: &[&str]) -> Option<&'static str> {
    // "You don't need to change the theme" asks for nothing.
    let may_leave_it = words.iter().any(|word| ["need", "have", "bother", "leave", "keep", "necessary"].contains(word));
    if may_leave_it && crate::cover::wants_nothing(&words.join(" ")) {
        return None;
    }
    let told = words;
    // "Why is the text so small, make it bigger" ends in an order.
    let words = match words {
        ["why", rest @ ..] if rest.iter().any(|word| ["make", "fix", "change", "turn", "remove", "hide"].contains(word)) => rest,
        ["why", ..] => return None,
        words if is_question(words) => return None,
        words => words,
    };
    let all_words = words;
    if is_too_light(words) {
        return Some("theme.dark");
    }
    if let Some(found) = in_the_sun(words).or_else(|| tinted(words)) {
        return Some(found);
    }
    let mut line = format!(" {} ", words.join(" "));
    for reason in REASONS {
        if line.contains(reason) {
            line = line.replace(&format!(" {reason} "), " ");
        }
    }
    // "I can't read these tiny letters" has the other way in it.
    if line.contains("cant read ") || line.contains("cannot read ") {
        line = [" tiny ", " small ", " little "].iter().fold(line, |line, small| line.replace(small, " "));
    }
    for (said, one) in TOGETHER {
        if line.contains(said) {
            line = line.replace(&format!(" {said} "), &if one.is_empty() { " ".into() } else { format!(" {one} ") });
        }
    }
    // In "the borders on my windows" it is no switch.
    let all: Vec<&str> = line.split_whitespace().collect();
    let is_place = |at: usize| {
        const PLACE: &[&str] = &["my", "the", "a", "this", "that", "all", "windows", "it", "here"];
        let before = at.checked_sub(1).map_or("", |at| all[at]);
        all[at] == "on" && !["turn", "switch", "back"].contains(&before) && all.get(at + 1).is_some_and(|next| PLACE.contains(next))
    };
    let line = (0..all.len()).map(|at| if is_place(at) { "at" } else { all[at] }).collect::<Vec<_>>().join(" ");
    let words: Vec<&str> = line.split_whitespace().collect();
    // "Shut down tomorrow" and "turn the computer off tonight" are for later, and
    // `talkback::needs` asks for the time. "See you tomorrow" says good bye.
    let is_later = all_words.contains(&"tonight") || all_words.contains(&"tomorrow") && !all_words.contains(&"see");
    if let Some(found) = inked(&words).or_else(|| pictured(&words)).or_else(|| powered(&words).filter(|_| !is_later)) {
        return Some(found);
    }
    // "The sound is completely gone", and "my teacher can't hear me".
    let is_gone = words.iter().any(|word| ["sound", "audio"].contains(word)) && words.iter().any(|word| ["gone", "vanished", "disappeared"].contains(word));
    if is_gone
        && words
            .iter()
            .all(|word| has_word(IDLE, word) || has_word("sound audio gone vanished disappeared completely totally suddenly", word))
    {
        return Some("sound.unmute");
    }
    if let [who @ .., "cant" | "cannot", "hear", "me"] = &words[..] {
        if (1..4).contains(&who.len()) && !who.contains(&"i") && !who.contains(&"if") && !who.contains(&"you") {
            return Some("mic.unmute");
        }
    }
    let words = without_whose(words);
    if tells_what_is(&words) || names_more(&words) {
        return None;
    }
    let words = turned(&words)?;
    if let Some(color) = color(&words) {
        return Some(color);
    }
    let has = |list: &str, word: &str| list.split_ascii_whitespace().any(|one| one == word);
    let any = |lists: &[&str], word: &str| lists.iter().any(|list| has(list, word));
    let fits = |rule: &Rule| {
        rule.has.iter().all(|lists| words.iter().any(|word| any(lists, word)))
            && words
                .iter()
                .all(|word| has(IDLE, word) || rule.has.iter().any(|lists| any(lists, word)) || any(rule.may, word))
    };
    let mut found: Vec<&str> = RULES.iter().filter(|rule| fits(rule)).map(|rule| rule.id).collect();
    found.dedup();
    // The one that says how far goes before the step.
    match found[..] {
        // To refresh a theme is to load the same one once more.
        // "One Dark" is the name of a theme.
        ["theme.dark" | "theme.light"] if ["1", "one"].contains(&words[0]) => None,
        ["theme.any"] if words.contains(&"refresh") => None,
        // "It never goes to sleep" is no wish to keep it awake.
        // "The volume is at max, that's too much".
        ["sound.set=100"] if told.windows(2).any(|pair| *pair == ["too", "much"]) => Some("sound.down"),
        ["awake.on"] if words.windows(2).any(|pair| pair[0] == "never" && ["goes", "sleeps", "falls"].contains(&pair[1])) => None,
        // "Turn bluetooth on and turn it off" is no restart.
        ["wifi.restart" | "bluetooth.restart" | "sound.restart"] if !comes_back(&words) => None,
        // Who wants to see them gets the list.
        ["theme.any"] if words.contains(&"themes") && ["show", "see", "pick", "choose"].iter().any(|word| words.contains(word)) => Some("theme.pick"),
        // "Cut the text" is about what it says.
        ["text.smaller"] if ["less", "cut", "drop"].iter().any(|word| words.contains(word)) && !words.iter().any(|word| word.contains("size")) => None,
        [one] => Some(one),
        // "A picture of this bit of the screen" names both.
        ref all if all.contains(&"shot.area") && all.iter().all(|id| id.starts_with("shot.")) => Some("shot.area"),
        ["light.up" | "light.down", far] if far.starts_with("light.set") => Some(far),
        // "No round corners" has a word for each.
        ["corners.sharp", "corners.round"] => Some("corners.sharp"),
        ["glass.on", "glass.off"] => Some("glass.off"),
        // "The music on through the speakers" is about where it plays.
        [.., "panel.sound"] | ["panel.sound", ..] => Some("panel.sound"),
        [.., "panel.bluetooth"] => Some("panel.bluetooth"),
        ["light.down", "light.set=1"] => Some("light.set=1"),
        _ => None,
    }
}

/// "Half of what it is now" and "twice as bright": the sound or the light of the
/// screen, by how much. The value says what to do with the one it has now.
/// `words` are as for `read`. "Volume to half" is 50% and "to a quarter" is 25%, and phrases read those.
pub fn measured(words: &[&str]) -> Option<&'static str> {
    const PARTS: &str = "half halve halves halved double doubled twice third quarter";
    const MAY: &str = "down up cut reduce lower drop decrease bring raise increase volume by in of than what was currently present its level again back loud quiet bright dim dark should enough everything more less only times times2";
    const SOUNDS: &str = "sound volume audio music song speakers headphones loud louder quiet quieter";
    const LIGHTS: &str = "brightness screen display monitor bright brighter dim dimmer dark darker backlight";
    // "The volume times two".
    let twice: Vec<&str> = match words.windows(2).position(|pair| pair[0] == "times" && ["2", "two"].contains(&pair[1])) {
        Some(at) => [&words[..at], &["double"], &words[at + 2..]].concat(),
        None => words.to_vec(),
    };
    let words = &twice[..];
    let part = words.iter().position(|word| has_word(PARTS, word))?;
    let has = |list: &str| words.iter().any(|word| has_word(list, word));
    let pair = |first: &str, then: &str| words[part.saturating_sub(1)..].windows(2).any(|pair| has_word(first, pair[0]) && has_word(then, pair[1]));
    let known = |word: &&str| [PARTS, MAY, SOUNDS, LIGHTS, IDLE].iter().any(|list| has_word(list, word));
    let (sound, light) = (has(SOUNDS), has(LIGHTS));
    // "Is it at half", "don't double it" and "the top half of the screen".
    if sound == light || !words.iter().all(known) || is_question(words) || words.iter().filter(|word| has_word(PARTS, word)).count() > 1 {
        return None;
    }
    let after = words.get(part + 1).copied().unwrap_or("");
    let before = part.checked_sub(1).map_or("", |at| words[at]);
    let to = ["to", "at"].contains(&before) || before == "a" && part > 1 && ["to", "at"].contains(&words[part - 2]);
    let of_now = pair("of", "what its it the my this that") || pair("what", "it its") || has("currently") || pair("than", "now");
    // "Half the screen" is a place on it.
    let is_level = sound || has("brightness backlight bright brighter dim dimmer dark darker");
    let how = match words[part] {
        _ if !is_level => return None,
        // "A bit more than half the volume" is near 50%.
        "half" if pair("than", "half") => "50",
        // "Twice as loud as it should be" wants half of it.
        "twice" | "double" if has("should") => "half",
        "twice" if after != "as" && after != "the" && !(after == "what" && of_now) => return None,
        "twice" | "double" | "doubled" if pair("as", "quiet dim dark") => "half",
        "twice" | "double" | "doubled" => "double",
        "half" if pair("as", "quiet dim dark") => return None,
        "half" if before == "by" && has("up raise increase louder brighter") => "more",
        "half" if of_now || ["in", "by"].contains(&before) || after == "as" || !to && ["the", "my", "this"].contains(&after) => "half",
        "halve" | "halved" | "halves" => "half",
        // "Go down to half brightness". The phrases have the plain ones.
        "half" if to && has("go") => "50",
        "third" if of_now => "third",
        "quarter" if of_now => "quarter",
        _ => return None,
    };
    Some(match (sound, how) {
        (true, "half") => "sound.set=half",
        (true, "double") => "sound.set=double",
        (true, "more") => "sound.set=more",
        (true, "third") => "sound.set=third",
        (true, "quarter") => "sound.set=quarter",
        (true, _) => "sound.set=50",
        (false, "half") => "light.set=half",
        (false, "double") => "light.set=double",
        (false, "more") => "light.set=more",
        (false, "third") => "light.set=third",
        (false, "quarter") => "light.set=quarter",
        (false, _) => "light.set=50",
    })
}

/// "Off and on", and "on and off again".
fn comes_back(words: &[&str]) -> bool {
    let off = words.iter().position(|word| ["off", "of"].contains(word));
    off < words.iter().rposition(|word| *word == "on") || words.iter().any(|word| ["again", "then", "back"].contains(word))
}

/// "The white background is too much for my eyes". White is a theme too, and this
/// asks for anything but that.
pub fn is_too_light(words: &[&str]) -> bool {
    const LIGHT: &str = "white light bright";
    const LOOK: &str = "theme background mode colors colours look";
    const HURTS: &str = "too hurts hurt hurting burns burning blinds blinding kills killing";
    let has = |list: &str| words.iter().any(|word| has_word(list, word));
    let known = |word: &&str| {
        [LIGHT, LOOK, HURTS, IDLE, "eyes stop everything everywhere screen dark darker"]
            .iter()
            .any(|list| has_word(list, word))
    };
    // "This is too white" names no lamp.
    let is_white = words.contains(&"white") && (has("its this thats everything everywhere all it") || words.len() < 5) && !words.contains(&"not");
    has(LIGHT) && (has(LOOK) || is_white) && has(HURTS) && words.iter().all(known)
}

/// "I can't see a thing with the sun coming in" and "I am outside and can't read
/// the screen" ask for more light, and not for bigger letters.
fn in_the_sun(words: &[&str]) -> Option<&'static str> {
    const SUN: &str = "sun sunlight sunshine sunny outside outdoors";
    const NOT: &str = "cant cannot barely hardly hard difficult";
    const MAY: &str = "and see read make out anything thing nothing shines shining hits on coming comes in through window sitting sit glare screen display monitor outside bright working garden balcony right";
    let has = |list: &str| words.iter().any(|word| has_word(list, word));
    let known = |word: &&str| [SUN, NOT, MAY, IDLE].iter().any(|list| has_word(list, word));
    (has(SUN) && has(NOT) && has("see read") && has("screen display monitor anything thing nothing") && words.iter().all(known)).then_some("light.up")
}

/// "Everything on the screen looks yellow, make it normal again" and "the screen has
/// a red glow, take it away". The night light does that.
fn tinted(words: &[&str]) -> Option<&'static str> {
    const TINTS: &str = "orange yellow yellowish red reddish amber brown brownish";
    const WHERE: &str = "screen display monitor picture color colour everything colors colours";
    const SAYS: &str = "is its are looks look looking went gone turned has got";
    const WHY: &str = "why all so back normal again tint glow tone shade filter away off remove rid out stop bring restore return turned went looking strange weird wrong suddenly and usual regular white take no";
    let has = |list: &str| words.iter().any(|word| has_word(list, word));
    let known = |word: &&str| [TINTS, WHERE, SAYS, WHY, IDLE].iter().any(|list| has_word(list, word));
    let wrong = has(SAYS) || has("normal away off remove rid stop no");
    // "Make the screen orange" wants it, and so does "a theme that is red".
    let wants = words.windows(2).any(|pair| ["more", "want", "make"].contains(&pair[0]) && has_word(TINTS, pair[1])) || !has(SAYS) && has("turned");
    (has(TINTS) && has("screen display monitor") && wrong && !wants && words.iter().all(known)).then_some("night.off")
}

/// The words without the name of a speaker, as only the list of them knows it:
/// "the sound should come out of the workshop speaker".
fn without_whose(words: Vec<&str>) -> Vec<&str> {
    const SPEAKERS: &str = "speaker speakers headphones headset soundbar tv telly";
    let is_sound = words.iter().any(|word| has_word("sound audio music", word));
    let Some(at) = words.iter().position(|word| has_word(SPEAKERS, word)).filter(|_| is_sound) else {
        return words;
    };
    let Some(from) = (at.saturating_sub(3)..at).rev().find(|from| ["the", "my", "our"].contains(&words[*from])) else {
        return words;
    };
    let leads = from
        .checked_sub(1)
        .is_some_and(|before| has_word("to through thru via on from of over at use", words[before]));
    let is_name = words[from + 1..at]
        .iter()
        .all(|word| !has_word(MORE_THAN_WHY, word) && !has_word(OUTS, word) && !["and", "of", "to", "from"].contains(word));
    if leads && is_name {
        [&words[..=from], &words[at..]].concat()
    } else {
        words
    }
}

fn has_word(list: &str, word: &str) -> bool {
    crate::request::in_list(list, word)
}

/// True if the words beside the name of a theme only ask for one.
pub fn is_about_a_theme(words: &[&str]) -> bool {
    const MAY: &str =
        "on or whatever like similar something anything 1 darker dark lighter light brighter example instance that for try back again one change switch which whichever";
    let has = |list: &str, word: &str| crate::request::in_list(list, word);
    let asks = words
        .iter()
        .any(|word| has(THEME, word) || has("something one 1 similar whatever switch try use put want", word));
    asks && !is_question(words) && words.iter().all(|word| has(IDLE, word) || has(THEME, word) || has(MAY, word))
}

/// "White letters on black" is a dark theme, and "a white background with black
/// writing" a light one.
fn inked(words: &[&str]) -> Option<&'static str> {
    const PAGE: &str = "background screen everything page desktop";
    const MAY: &str = "on with and easier like";
    let has = |list: &str, word: &str| crate::request::in_list(list, word);
    let at = |color: &str| words.iter().position(|word| *word == color);
    let (black, white) = (at("black")?, at("white")?);
    if !words
        .iter()
        .all(|word| ["black", "white"].contains(word) || [IDLE, TEXT, PAGE, MAY].iter().any(|list| has(list, word)))
    {
        return None;
    }
    let next = |at: usize, list: &str| words.get(at + 1).is_some_and(|word| has(list, word));
    match (next(black, TEXT) || next(white, PAGE), next(white, TEXT) || next(black, PAGE)) {
        (true, false) => Some("theme.light"),
        (false, true) => Some("theme.dark"),
        _ => None,
    }
}

/// "A photo of the children as the background" and "a wallpaper with mountains".
/// Makase knows no picture by what is on it, so the list opens.
fn pictured(words: &[&str]) -> Option<&'static str> {
    const PAPER: &[&str] = &["wallpaper", "background", "backdrop"];
    const PHOTO: &[&str] = &["photo", "picture", "pic", "image", "photograph"];
    const WISHES: &[&str] = &[
        "put",
        "set",
        "use",
        "want",
        "change",
        "have",
        "make",
        "give",
        "something",
        "another",
        "different",
        "new",
        "need",
        "like",
        "find",
    ];
    let has = |list: &[&str]| words.iter().any(|word| list.contains(word));
    let pair = |first: &[&str], then: &[&str]| words.windows(2).any(|pair| first.contains(&pair[0]) && then.contains(&pair[1]));
    let paper = has(PAPER) || words.windows(3).any(|all| PHOTO.contains(&all[0]) && ["at", "in"].contains(&all[1]) && all[2] == "the") && has(&["back"]);
    let shows = pair(PHOTO, &["of", "with"]) || pair(&["own"], PHOTO) || pair(&["something", "one", "wallpaper", "background"], &["with", "of"]);
    // "The background of this picture" is what is on it, and "when" is no picture.
    let other = has(&[
        "when", "every", "at", "not", "dont", "never", "if", "and", "terminal", "window", "windows", "remove", "delete", "document",
    ]) && !has(&["back"]);
    (paper && shows && (has(WISHES) || PAPER.contains(&words[0])) && !other && !pair(&["of", "with"], &["this", "it"])).then_some("wall.pick")
}

/// "Turn it off, good night" and "the computer restart please". "It" alone may be
/// anything, so something has to say that it is the computer.
fn powered(words: &[&str]) -> Option<&'static str> {
    const COMPUTER: &[&str] = &["computer", "laptop", "pc", "machine"];
    const NIGHT: &[&str] = &["night", "goodnight", "gn", "bed", "nighty", "bye", "goodbye"];
    const MAY: &str =
        "good off down shut shutdown power it all everything im going heading leaving to bed done finished finish home see you tomorrow then and ya reboot restart again sleep off";
    let has = |list: &[&str]| words.iter().any(|word| list.contains(word));
    let known = |word: &&str| [IDLE, MAY].iter().any(|list| crate::request::in_list(list, word)) || NIGHT.contains(word);
    // "Restart it" may be for Wi-Fi or the sound, and a question follows.
    if !(2..=12).contains(&words.len()) || !words.iter().all(known) || has(&["rather", "can", "should"]) && has(&["i"]) {
        return None;
    }
    let pair = |first: &[&str], then: &str| words.windows(2).any(|pair| first.contains(&pair[0]) && pair[1] == then);
    // "That night thing" is the night light.
    let says_bye = words.last().is_some_and(|last| NIGHT.contains(last)) && !pair(&["at", "by", "every"], words[words.len() - 1]) && !has(&["that", "this", "thing"]);
    let leaves = says_bye || has(&["tomorrow", "leaving"]) || has(&["done", "finished", "finish"]) || pair(&["going", "heading"], "home");
    // "Turn it off on my computer" is about something else.
    let is_it = has(&["it"]) && has(COMPUTER);
    let named = has(COMPUTER) && !is_it;
    let off = has(&["turn", "switch", "power"]) && has(&["off"])
        || pair(&["shut"], "down")
        || pair(&["shut"], "it")
        || has(&["shutdown"])
        || pair(COMPUTER, "off")
        || pair(&["everything", "all"], "off");
    if has(&["restart", "reboot"]) {
        return (!has(&["off", "down", "sleep"]) && named).then_some("restart");
    }
    if off {
        return (!has(&["sleep", "again"]) && (named || leaves)).then_some("shutdown");
    }
    (has(&["sleep"]) && named && !has(&["going", "from", "off", "down", "again", "let"])).then_some("sleep")
}

/// "My bar is gone" and "I get no notifications" ask for nothing, or for the other way.
fn tells_what_is(words: &[&str]) -> bool {
    const STATES: &[&str] = &["gone", "hidden", "away", "silent", "quiet", "muted", "disabled", "none", "on", "off", "back"];
    const HAS: &[&str] = &["is", "are", "its", "theres", "have", "has", "get", "got", "see", "ive"];
    words.windows(2).enumerate().any(|(at, pair)| {
        // "I want to have no borders", and "I have no use for the dock".
        let is_wanted = at > 0 && ["to", "can", "could", "please", "me"].contains(&words[at - 1]);
        let is_use = words.get(at + 2).is_some_and(|word| ["need", "use", "wish"].contains(word));
        (["is", "are", "its"].contains(&pair[0]) && STATES.contains(&pair[1])) || (HAS.contains(&pair[0]) && pair[1] == "no" && !is_wanted && !is_use)
    })
}

/// True if a word points at more than the look: what is on the bar, one window,
/// a picture at hand.
fn names_more(words: &[&str]) -> bool {
    let has = |word: &str| words.contains(&word);
    let skips = |word: &&&str| ["the", "my", "this", "that", "a", "our"].contains(*word);
    let inside = (1..words.len()).any(|at| {
        let before = words[..at].iter().rev().find(|word| !skips(word)).copied().unwrap_or_default();
        ["bar", "dock", "taskbar", "waybar", "topbar"].contains(&words[at]) && ["from", "in", "at", "to", "of", "into"].contains(&before)
    });
    let pairs = |first: &[&str], then: &[&str]| words.windows(2).any(|pair| first.contains(&pair[0]) && then.contains(&pair[1]));
    let paper = ["wallpaper", "background", "picture", "image", "photo"].iter().any(|word| has(word));
    // "A photo of this corner of the screen".
    let is_part = ["part", "bit", "piece", "corner", "section", "area", "region"].iter().any(|word| has(word));
    inside
        || pairs(&["this", "that"], &["window", "popup", "alert", "notification", "banner"])
        || (paper && !is_part && (has("as") || pairs(&["of", "to", "with", "use"], &["this", "that", "it"])))
        || (has("love")
            && pairs(
                &["my", "this", "the"],
                &["red", "orange", "yellow", "green", "blue", "purple", "pink", "brown", "black", "gray", "grey"],
            ))
}

/// The words with "too bright", "less bright" and "not bright" as the way that
/// asks for. `None` for what only says how it is, such as "the text is bigger".
fn turned<'a>(words: &[&'a str]) -> Option<Vec<&'a str>> {
    const MUCH: &[&str] = &[
        "too", "so", "very", "really", "way", "far", "rather", "quite", "pretty", "super", "much", "bit", "little", "a", "such",
    ];
    const IS: &[&str] = &["is", "are", "looks", "its", "thats", "seems", "feels"];
    const COMPARES: &[&str] = &[
        "bigger",
        "larger",
        "smaller",
        "brighter",
        "darker",
        "dimmer",
        "wider",
        "thicker",
        "thinner",
        "back",
        "on",
        "off",
        "new",
        "different",
    ];
    let other = |word: &str| OTHER_WAY.iter().find(|(from, _)| *from == word).map(|(_, to)| *to);
    let mut out: Vec<&str> = Vec::new();
    for (at, word) in words.iter().enumerate() {
        let before = &words[..at];
        let degrees = before.iter().rev().take_while(|word| MUCH.contains(word)).count();
        let leads = before.len().checked_sub(degrees + 1).map_or("", |at| before[at]);
        let strong = before[at - degrees..].iter().any(|word| ["too", "so", "very", "really", "such"].contains(word));
        let is = IS.contains(&leads);
        let less = ["less", "not"].contains(&leads);
        match other(word) {
            // "It is not too bright" is fine as it is.
            Some(_) if leads == "not" && is_told(before) => return None,
            Some(to) if less || strong || is => {
                while less && out.last().is_some_and(|last| *last != leads) {
                    out.pop();
                }
                if less {
                    out.pop();
                }
                out.push(to);
            }
            None if is && COMPARES.contains(word) => return None,
            _ => out.push(word),
        }
    }
    Some(out)
}

/// True if what comes before a "not" says how something is.
fn is_told(before: &[&str]) -> bool {
    before
        .iter()
        .rev()
        .skip_while(|word| **word != "not")
        .nth(1)
        .is_some_and(|word| ["is", "are", "its"].contains(word))
}

/// A question is for an answer: "is the bar hidden", "should I use a dark theme".
pub fn is_question(words: &[&str]) -> bool {
    const ASKS: &[&str] = &[
        "is", "are", "am", "do", "does", "did", "has", "what", "whats", "which", "how", "when", "where", "who", "should",
    ];
    let start = words.iter().take(3).copied().collect::<Vec<_>>();
    match start[..] {
        ["is" | "are", "there", ..] | ["do", "you" | "we", "have"] | ["do", "not", ..] => false,
        [first, ..] => ASKS.contains(&first),
        [] => true,
    }
}

/// "A green theme", in any order. One color, and the theme or all of the desktop.
fn color(words: &[&str]) -> Option<&'static str> {
    const COLORS: &[(&str, &str)] = &[
        ("theme.red", "red reddish crimson"),
        ("theme.orange", "orange amber"),
        ("theme.yellow", "yellow golden"),
        ("theme.green", "green greenish jade mint"),
        ("theme.blue", "blue bluish teal cyan navy"),
        ("theme.purple", "purple violet lavender lilac"),
        ("theme.pink", "pink pinkish"),
        ("theme.brown", "brown brownish"),
        ("theme.black", "black"),
        ("theme.gray", "gray grey"),
    ];
    const MAY: &str =
        "vibe vibes feel mood calm calmer cheerful nicer prettier pretty gentle soft warm fancy ish am fond love favorite favourite nice great lovely good cool color colour tones something anything more mostly dominant pick choose find show change another new different";
    let has = |list: &str, word: &str| list.split_ascii_whitespace().any(|one| one == word);
    let hue = |word: &str| COLORS.iter().find(|(_, list)| has(list, word)).map(|(id, _)| *id);
    let mut hues: Vec<&str> = words.iter().filter_map(|word| hue(word)).collect();
    hues.dedup();
    let [only] = hues[..] else { return None };
    // "Everything is red" wants no more of it.
    if words.iter().any(|word| ["is", "are", "looks"].contains(word)) {
        return None;
    }
    let about = words.iter().any(|word| has(THEME, word) || has("everything desktop", word)) || words.windows(2).any(|pair| pair == ["it", "all"])
        // "Something calmer, green maybe".
        || words.iter().any(|word| ["something", "anything"].contains(word));
    // "A dark green theme".
    let words: Vec<&str> = (0..words.len())
        .filter(|at| !(["dark", "light", "deep", "pale"].contains(&words[*at]) && words.get(at + 1).is_some_and(|next| hue(next).is_some())))
        .map(|at| words[at])
        .collect();
    let rest = |word: &str| hue(word).is_some() || has(IDLE, word) || has(THEME, word) || has(ALL, word) || has(MAY, word);
    (about && words.iter().all(|word| rest(word))).then_some(only)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phrase;

    fn card(request: &str) -> &'static str {
        let words: Vec<String> = request.split(' ').map(phrase::plain).collect();
        read(&words.iter().map(String::as_str).collect::<Vec<_>>()).unwrap_or("none")
    }

    #[test]
    fn a_wish_is_read_in_any_order() {
        for (request, id) in [
            // What it should not be says the same once more.
            ("i want everything dark not white", "theme.dark"),
            ("everything black instead of white", "theme.dark"),
            ("quieter please not louder", "sound.down"),
            ("quieter and not silent and dark", "none"),
            ("this is too white", "theme.dark"),
            // It goes dark, and should not.
            ("this thing went to sleep again stop it from doing that", "awake.on"),
            ("the screen shouldnt go off during the movie", "awake.on"),
            ("it keeps locking me out make it stop", "awake.on"),
            ("dont turn off the computer", "none"),
            ("it never goes to sleep", "none"),
            ("the volume is at max thats too much", "sound.down"),
            ("the lamp keeps going off stop it", "none"),
            ("the headphones dont work turn bluetooth off and back on", "bluetooth.restart"),
            ("the wifi is so slow turn it off and on", "wifi.restart"),
            ("the wifi is slow turn it off", "none"),
            ("im leaving turn it off", "shutdown"),
            ("computer off please", "shutdown"),
            ("its so slow reboot it", "restart"),
            ("up the font size", "text.bigger"),
            ("the font is so tiny make it bigger", "text.bigger"),
            ("why is the font so tiny make it bigger", "text.bigger"),
            ("go down a font size", "text.smaller"),
            ("less big text", "text.smaller"),
            ("lighten the display a bit", "light.up"),
            ("could the picture on my screen be a little less bright", "light.down"),
            ("the screen down to the dimmest setting", "none"),
            ("dimmest setting please", "light.set=1"),
            ("turn the blue down a bit", "night.on"),
            ("the screen is yellowish make it normal", "night.off"),
            ("switch everything over to dark", "theme.dark"),
            ("shuffle my theme", "theme.any"),
            ("i am fond of pink is there a theme in pink", "theme.pink"),
            ("a touch more space between the windows", "gaps.apart"),
            ("i dont like round corners", "corners.sharp"),
            ("holy crap thats bright turn it down", "light.down"),
            ("cant read the text its super small", "text.bigger"),
            ("dark theme off", "theme.light"),
            ("would you change the appearance to dark", "theme.dark"),
            ("highest brightness", "light.set=100"),
            ("i should like to see a different colour scheme", "theme.any"),
            ("bring back light mode", "theme.light"),
            ("orange vibes for my theme", "theme.orange"),
            ("windows with soft corners", "corners.round"),
            ("shush the notifications im in class", "quiet.on"),
            ("i want to have no borders", "borders.off"),
            ("i have no use for the dock", "dock.off"),
            ("turn on the dock", "dock.show"),
            ("hide the bar right now", "bar.hide"),
            ("im sick of this theme", "theme.any"),
            ("show me some different themes", "theme.pick"),
            ("lowest brightness", "light.set=1"),
            ("make my windows a little more see-through", "glass.on"),
            ("windows a bit less transparent", "glass.off"),
            ("make more low the volume", "sound.down"),
            ("the sound is way too loud", "sound.down"),
            ("the volume is so low", "sound.up"),
            ("more high the sound please", "sound.up"),
            ("play it as loud as it goes", "none"),
            ("as loud as it goes please", "sound.set=100"),
            ("take the sound off", "sound.mute"),
            ("undo the mute of the speakers", "sound.unmute"),
            ("the microphone off please", "mic.mute"),
            ("more quiet please", "sound.down"),
            ("this is a bit too quiet", "sound.up"),
            ("make stop the music", "media.pause"),
            ("put again the last song", "media.prev"),
            ("put me the following song", "media.next"),
            ("make more dark the screen", "light.down"),
            ("the screen keeps going dark after a few minutes", "awake.on"),
            ("i want to make a video of the screen with sound", "record.start"),
            ("type the words with my voice", "dictation"),
            ("put the laptop on max performance", "power.fast"),
            ("a dark green theme", "theme.green"),
            ("quieter but not silent", "sound.down"),
            ("turn everything up to 11", "sound.set=100"),
            ("stop whatever is making that noise", "sound.mute"),
            ("back to normal brightness", "light.set=70"),
            ("its 2am and this screen is a torch", "light.down"),
            ("make it less blue", "night.on"),
            ("turn the orange off the screen it looks weird now", "night.off"),
            ("turn off that night thing", "night.off"),
            ("something calmer green maybe", "theme.green"),
            ("everything black with white letters", "theme.dark"),
            ("a white background with black writing please", "theme.light"),
            ("this theme is way too bright gimme a dark one", "theme.dark"),
            ("change the picture at the back to something with flowers", "wall.pick"),
            ("set the wallpaper to that pic of my dog", "wall.pick"),
            ("put the clock up where i can see it", "panel.calendar"),
            ("use the usb mic instead", "panel.sound"),
            ("which mic is it using", "panel.sound"),
            ("the sound is coming out the telly put it back to the computer", "panel.sound"),
            ("turn off notifications recording vocals", "quiet.on"),
            ("the messages keep popping up in the corner", "quiet.on"),
            ("i can have the messages back now", "quiet.off"),
            ("kill bluetooth its messing with the 2.4 mic", "bt.off"),
            ("bluetooth speaker on please the jbl", "panel.bluetooth"),
            ("wifi off n on again", "wifi.restart"),
            ("hide the top bar for the demo", "bar.hide"),
            ("record the screen so i can show my teacher", "record.start"),
            ("only a bit of the screen i want a picture of", "shot.area"),
            ("the keyboard is so dark i cannot see the keys", "keylight.up"),
            ("ok it can sleep like normal again", "awake.off"),
            ("the screen keeps going black stop it from going black", "awake.on"),
            ("turn it off night", "shutdown"),
            ("shut it down see you tomorrow", "shutdown"),
            ("the computer restart please", "restart"),
            ("restart it its being so slow", "restart"),
            ("the computer to sleep", "sleep"),
            ("what color is that i need the hex", "pick.color"),
            ("how much longer do the eggs need", "reminders.show"),
            ("what reminders have i got", "reminders.show"),
            ("the letters are too small again i cant read a thing", "text.bigger"),
            ("the sound is completely gone", "sound.unmute"),
            ("my teacher cant hear me", "mic.unmute"),
            ("this yellow colour is strange", "night.off"),
            ("i am finished filming you can stop", "record.stop"),
            ("can you pick the colour from this picture", "pick.color"),
            ("not this song the one before", "media.prev"),
            ("i want a theme that is green", "theme.green"),
            ("the screen is all orange put it back to normal", "night.off"),
            ("my screen has a red glow take it away", "night.off"),
            ("everything on this screen looks yellow make it normal again", "night.off"),
            ("turn the orange thing off", "night.off"),
            ("get that yellow colour off my screen", "night.off"),
            ("the white background is too much for my eyes", "theme.dark"),
            ("switch the wifi off and straight back on", "wifi.restart"),
            ("bluetooth is stuck turn it off and on", "bluetooth.restart"),
            ("the picture on my screen is yellow", "night.off"),
            ("no orange screen please", "night.off"),
            ("i cant stand these colours any longer", "theme.pick"),
            ("bigger text but only a little", "text.bigger"),
            ("i cant see a thing on this screen with the sun coming in", "light.up"),
            ("i am sitting outside and cant read the screen", "light.up"),
            ("its far too bright in here at this time of night", "light.down"),
            ("light mode is burning my eyes make it stop", "theme.dark"),
            ("i dont like these colours can i have others", "theme.pick"),
            ("show me other colour schemes", "theme.pick"),
            ("switch to a light theme you cant see anything on the projector", "theme.light"),
            ("a light theme for the day please", "theme.light"),
            ("i dont like this picture on the back give me another one", "wall.next"),
            ("make the letters bigger in everything", "text.bigger"),
            ("sound should come out of the workshop speaker not the laptop", "panel.sound"),
            ("send the audio to the living room speaker", "panel.sound"),
            ("play the sound out of the projector speakers", "panel.sound"),
            ("use my usb mic instead of the built in one", "panel.sound"),
            ("take a picture of just this bit of the screen", "shot.area"),
            ("i just want a picture of this one corner of the screen for a customer", "shot.area"),
            ("take a photo of this corner of the screen please", "shot.area"),
            ("capture only the top part of my screen", "shot.area"),
            ("turn the wifi of and on again", "wifi.restart"),
            ("turn the sound off and then on again", "sound.restart"),
        ] {
            assert_eq!(card(request), id, "{request}");
        }
    }

    #[test]
    fn one_word_too_many_and_there_is_no_answer() {
        for request in [
            "make the text bigger in firefox",
            "make the text bigger at night",
            "dont make the text bigger",
            "you dont need to change the theme",
            "no need to make the text bigger",
            "never dim the screen",
            "dim the screen when i leave",
            "dim the screen at night",
            "is the bar hidden",
            "should i use a dark theme",
            "the text is bigger",
            "the screen is not too bright",
            "i like the dark theme",
            "make the text bigger and smaller",
            "a bigger screen",
            "show me my notifications",
            "clear the notifications",
            "make the bar bigger",
            "turn the blue light filter off",
            "make this window red",
            "a picture of the desktop",
            "what makes the screen so dark",
            "the last wallpaper",
            "no more night mode",
            "why is the font so tiny",
            "why is the screen so dark",
            "a letter with large print",
            "make the windows less round",
            "put the text back",
            "turn off the screen",
            "turn the light off",
            "my bar is gone",
            "there is no bar",
            "i get no notifications",
            "the notifications are silent",
            "remove this from the dock",
            "get rid of that thing in the bar",
            "show the dock on the right",
            "put the bar back on the right",
            "set it to the highest setting",
            "maximum screen",
            "use this picture as my new background",
            "change the background of this picture",
            "change my wallpaper to this",
            "refresh the theme",
            "i love my green theme",
            "this is a sick theme",
            "dark theme in the evening",
            "cut this text",
            "less text",
            "brighter colors",
            "snooze this alert",
            "remove the border of this window",
            "dont stop the music",
            "the volume at 10",
            "more music",
            "stop the music at 10",
            "turn the sound off in firefox",
            "the last song of the album",
            "stop the recording of the screen",
            "send the video to the screen",
            "the microphone is on",
            "the sound is off",
            "there is no sound",
            "mouse at max speed",
            "the music when i lock the screen",
            "turn it off",
            "turn it off at night",
            "restart it",
            "restart",
            "the wifi is stuck give it a restart",
            "steam is frozen restart it",
            "one dark",
            "different font",
            "turn it off on my computer",
            "do not restart the computer",
            "the screen is too strong make it 40",
            "hide the bar when i film",
            "mute the sound for 10 minutes",
            "turn off the notifications i get from slack",
            "turn the notifications off but not for slack",
            "how long until the weekend",
            "how long is the film",
            "picture in picture window",
            "a picture of my dog",
            "the background of this picture",
            "the sound comes out of only one ear",
            "turn bluetooth off at 10",
            "stop the computer",
            "put it to sleep again",
            "play a different artist",
            "black and white photos",
            "make the screen orange",
            "i want a red screen",
            "my red screen is at home",
            "the sun is out",
            "i cant see the sun",
            "turn the wifi off again",
            "turn the wifi off and bluetooth on",
            "turn on bluetooth and turn off bluetooth",
            "i like the white background",
            "turn the sound on again",
            "different colors in the terminal",
            "send the audio to my brother",
        ] {
            assert_eq!(card(request), "none", "{request}");
        }
    }

    #[test]
    fn a_part_of_what_it_is_now() {
        let how = |request: &str| {
            let words: Vec<String> = request.split(' ').map(phrase::plain).collect();
            measured(&words.iter().map(String::as_str).collect::<Vec<_>>()).unwrap_or("none")
        };
        for (request, id) in [
            ("make the sound half of what it is now", "sound.set=half"),
            ("cut the volume in half", "sound.set=half"),
            ("volume times two", "sound.set=double"),
            ("go down to half brightness", "light.set=50"),
            ("half the volume please", "sound.set=half"),
            ("halve the volume", "sound.set=half"),
            ("bring the brightness down by half", "light.set=half"),
            ("make it half as loud", "sound.set=half"),
            ("the sound is twice as loud as it should be", "sound.set=half"),
            ("double the brightness", "light.set=double"),
            ("make the screen twice as bright", "light.set=double"),
            ("twice as loud please", "sound.set=double"),
            ("a quarter of the volume is enough", "sound.set=quarter"),
            ("the volume should be half of this", "sound.set=half"),
            ("make it a bit more than half the volume", "sound.set=50"),
            ("put the brightness of my monitor at half", "none"),
            ("volume to a third", "none"),
            // 50%, which the phrases know.
            ("volume to half", "none"),
            ("half volume", "none"),
            ("half brightness", "none"),
            // No level of anything.
            ("half the screen", "none"),
            ("the left half of the screen", "none"),
            ("turn the volume up by half", "sound.set=more"),
            ("turn the volume up twice", "none"),
            ("dont double the volume", "none"),
            ("is the volume at half", "none"),
            ("half the music in spotify", "none"),
            ("double click the sound icon", "none"),
        ] {
            assert_eq!(how(request), id, "{request}");
        }
    }
}
