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
const IDLE: &str = "a an the my your our this that these those it its is are be i im ive id ill me we us you u please pls plz thanks thank kindly just now \
    to of on in at for from with by as so would could can will should might may want wanna need wish prefer rather have has get give let make set put \
    turn switch go do use try bit little touch tad notch step slightly somewhat much way far too very really quite pretty super even some any one \
    here there ok okay hey hi ugh omg lol ow wow man dude bro yo um well yeah yes oh ah aah argh god because cause cuz since quick quickly \
    computer laptop pc machine holy crap shit damn jeez wtf thats thing things kind sort over rn bc asap time all whole entire been feels looks \
    seems fix adjust mind possible perhaps maybe";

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

const SOUND: &str = "volume sound audio speakers headphones";
const LOUDER: &str = "louder higher up raise increase boost crank pump";
const QUIETER: &str = "quieter lower down decrease reduce softer less";
const MIC: &str = "microphone mic";
const MUSIC: &str = "music song track";

/// True for a word that may stand beside any wish and changes none.
pub fn is_idle(word: &str) -> bool {
    IDLE.split_whitespace().any(|idle| idle == word)
}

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
    rule("text.bigger", &[&[TEXT], &[BIGGER, MORE]], &[PLACES, UP_DOWN, "read easier more"]),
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
    rule("theme.dark", &[&["dark darker"], &[THEME, ALL]], &[PLACES, "back bring change"]),
    rule("theme.light", &[&["light lighter"], &[THEME]], &[ALL, PLACES, "back bring change"]),
    rule("theme.light", &[&["bright brighter"], &["theme themes look"]], &[ALL, PLACES, "back bring change"]),
    rule("theme.light", &[&["light lighter"], &["everything desktop"]], &[PLACES, "back"]),
    rule("theme.light", &[&["dark"], &["theme"], &["off no without"]], &[]),
    rule("theme.dark", &[&["light bright"], &["theme"], &["off no without"]], &[]),
    rule("theme.any", &[&["theme themes skin look"], &[ANOTHER]], &[PLACES, ALL, "no up pick choose something out see show"]),
    rule("theme.any", &[&["surprise"], &["theme themes look"]], &["another new different"]),
    rule("wall.next", &[&["wallpaper wallpapers background backgrounds"], &[ANOTHER]], &["desktop picture image photo no up pick something behind windows"]),
    rule("wall.next", &[&["picture image photo"], &["behind desktop"], &["another other new different next random"]], &["windows up"]),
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
    rule("dock.hide", &[&["dock"], &[OFF]], &[PLACES, "itself automatically auto"]),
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
    rule("media.pause", &[&["music song playback"], &["pause stop halt"]], &["playing"]),
    rule("media.next", &[&["song track"], &["next skip following"]], &[]),
    rule("media.prev", &[&["song track"], &["previous before earlier last"]], &["again back play hear listen"]),
    rule("power.fast", &[&["performance speed"], &["max maximum full high highest top"]], &["mode profile power"]),
    rule("power.save", &[&["battery power energy"], &["save saver saving preserve spare"]], &["mode profile"]),
    rule("power.balanced", &[&["balanced"], &["power mode profile performance"]], &[]),
    rule("awake.on", &[&[SCREEN], &["keeps"], &["black dark blank asleep dimming sleeping locking off"]], &["going turning falling after few minutes stop itself"]),
    rule("record.start", &[&["record recording filming film"], &[SCREEN]], &["video sound audio voice start"]),
    rule("record.start", &[&["video movie"], &["of"], &[SCREEN]], &["sound audio voice start record film"]),
    rule("dictation", &[&["voice"], &["type write typing writing"]], &["words text"]),
    rule("quiet.on", &[&[ALERTS], &[QUIET]], &["moment while see any showing sending giving"]),
    rule("quiet.off", &[&[ALERTS], &["on back resume allow unmute enable unblock"]], &["through in"]),
    rule("shot.any", &[&["screenshot screengrab"]], &["take grab snap"]),
    rule("shot.area", &[&["screenshot grab capture snip"], &["part piece area region section corner selection"]], &["take select", SCREEN]),
    rule("shot.screen", &[&["screenshot"], &["everything", SCREEN]], &["take grab capture"]),
];

/// The card with its value, such as `light.set=100`. `words` are as
/// `phrase::plain` gives them, with the short forms of a chat written out.
pub fn read(words: &[&str]) -> Option<&'static str> {
    if words.len() > 20 {
        return None;
    }
    // "You don't need to change the theme" asks for nothing.
    let may_leave_it = words.iter().any(|word| ["need", "have", "bother", "leave", "keep", "necessary"].contains(word));
    if may_leave_it && crate::cover::wants_nothing(&words.join(" ")) {
        return None;
    }
    // "Why is the text so small, make it bigger" ends in an order.
    let words = match words {
        ["why", rest @ ..] if rest.iter().any(|word| ["make", "fix", "change", "turn", "remove", "hide"].contains(word)) => rest,
        ["why", ..] => return None,
        words if is_question(words) => return None,
        words => words,
    };
    let mut line = format!(" {} ", words.join(" "));
    for reason in REASONS {
        if line.contains(reason) {
            line = line.replace(&format!(" {reason} "), " ");
        }
    }
    for (said, one) in TOGETHER {
        if line.contains(said) {
            line = line.replace(&format!(" {said} "), &format!(" {one} "));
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
        ["theme.any"] if words.contains(&"refresh") => None,
        // Who wants to see them gets the list.
        ["theme.any"] if words.contains(&"themes") && ["show", "see", "pick", "choose"].iter().any(|word| words.contains(word)) => Some("theme.pick"),
        // "Cut the text" is about what it says.
        ["text.smaller"] if ["less", "cut", "drop"].iter().any(|word| words.contains(word)) && !words.iter().any(|word| word.contains("size")) => None,
        [one] => Some(one),
        ["light.up" | "light.down", far] if far.starts_with("light.set") => Some(far),
        // "No round corners" has a word for each.
        ["corners.sharp", "corners.round"] => Some("corners.sharp"),
        ["glass.on", "glass.off"] => Some("glass.off"),
        _ => None,
    }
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
    inside
        || pairs(&["this", "that"], &["window", "popup", "alert", "notification", "banner"])
        || (paper && (has("as") || pairs(&["of", "to", "with", "use"], &["this", "that", "it"])))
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
fn is_question(words: &[&str]) -> bool {
    const ASKS: &[&str] = &[
        "is", "are", "am", "do", "does", "did", "has", "what", "whats", "which", "how", "when", "where", "who", "should",
    ];
    let start = words.iter().take(3).copied().collect::<Vec<_>>();
    match start[..] {
        ["is" | "are", "there", ..] | ["do", "you", "have"] | ["do", "not", ..] => false,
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
        "vibe vibes feel mood am fond love favorite favourite nice great lovely good cool color colour tones something anything more mostly dominant pick choose find show change another new different";
    let has = |list: &str, word: &str| list.split_ascii_whitespace().any(|one| one == word);
    let hue = |word: &str| COLORS.iter().find(|(_, list)| has(list, word)).map(|(id, _)| *id);
    let mut hues: Vec<&str> = words.iter().filter_map(|word| hue(word)).collect();
    hues.dedup();
    let [only] = hues[..] else { return None };
    // "Everything is red" wants no more of it.
    if words.iter().any(|word| ["is", "are", "looks"].contains(word)) {
        return None;
    }
    let about = words.iter().any(|word| has(THEME, word) || has("everything desktop", word)) || words.windows(2).any(|pair| pair == ["it", "all"]);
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
            ("i have no use for the dock", "dock.hide"),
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
            ("i want a theme that is green", "theme.green"),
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
        ] {
            assert_eq!(card(request), "none", "{request}");
        }
    }
}
