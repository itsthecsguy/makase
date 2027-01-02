//! Questions about this computer by the words in them, whatever their order.
//!
//! The phrases of a card know the usual ways to ask. Here a question only has to name
//! the thing, and every other word has to be one that goes with it. One word too many
//! and it is about something else, which the card would answer wrongly.

/// Words that say nothing about what is asked. No order begins with one of these.
const IDLE: &str = "what what's whats which who where where's when how is are am was were do does did don't doesn't isn't has have had having i've can could will would \
    should may the a an my this that these those your its it's it i me we us you he she they here there now right currently at moment already still yet ever even \
    actually really just please tell know see shown check in of on for with by to from as and or not no any some one ones kind sort exactly again so well my's \
    computer computers computer's laptop laptops laptop's machine pc system omarchy omarchy's desktop box thing things name called want need find out look like happens happen get gets got \
    give set if whether anything something much many long time times today lately new current being be been up down good";

/// A thing that is asked about.
struct About {
    /// A question that the card takes.
    way: &'static str,
    /// The words for the thing, with a comma between entries. All words of one entry
    /// have to be there, and a lone one takes the form of a question.
    needs: &'static str,
    /// The other words that go with it.
    with: &'static str,
}

const fn about(way: &'static str, needs: &'static str, with: &'static str) -> About {
    About { way, needs, with }
}

/// The first that fits counts.
const ABOUT: &[About] = &[
    about(
        "which wifi networks are saved",
        "wifi saved, network saved, networks saved, wifi save, networks save, networks joined, wifi joined, networks remembered, wifi know, networks know, connect itself networks, \
         join itself networks, networks used before, wifi remembered, networks connect automatically, known networks",
        "wifi network networks save saved joined join used before remember remembered remembers know knows known connect connects itself automatically list all before password passwords office home",
    ),
    about(
        "what wifi networks are near me",
        "wifi here, networks near, networks nearby, wifi nearby, networks around, wifi around, other wifi, wifi near, wifi range, networks range, other networks, networks close, wifi close, \
         find wifi, join wifi here, networks here, networks available, wifi available, free wifi",
        "wifi network networks near nearby around other range close me join available free open list strongest public",
    ),
    about(
        "is the ethernet cable plugged in",
        "ethernet, network cable, lan cable, lan, cable wifi, wired connection, wired link, wired network, wired, plugged into router, internet cable, over cable, by cable, network cord",
        "cable wifi wired into router connection link network internet lan cord port plugged plug router over through via connected connection work works working notice noticed detect detected active \
         or using use coming comes speed wireless",
    ),
    about(
        "which bluetooth devices are paired",
        "paired, pair, list paired, bluetooth saved, bluetooth know, bluetooth known",
        "bluetooth devices device gadgets gadget headphones headphone earbuds mouse keyboard speaker speakers controller list all every saved know knows known over old phone before",
    ),
    about(
        "what is the ip of my router",
        "router ip, router address, router reach, router number, router login, gateway, router page, box internet ip, ip router",
        "router ip address number reach login page opens open default gateway gives internet network modem",
    ),
    about(
        "what is my mac address",
        "mac address, hardware address, physical address, mac card, burned address, mac number",
        "mac address hardware physical network card wifi ethernet port burned into school work ask number adapter",
    ),
    about("is tailscale on", "tailscale, tailnet", "tailscale tailnet connected connect connection running run work works working signed installed stopped off active state status machines reach using"),
    about(
        "is ssh enabled",
        "ssh, sshd, remote login, log in another computer, into another computer, sign in another computer",
        "ssh sshd server remote login logins remotely log sign into another other friend friends someone somebody anyone people enabled enable running run open active turned turn off state status \
         accept accepts take takes allow allows connect access",
    ),
    about(
        "is the firewall on",
        "firewall, ufw, incoming connections, incoming traffic, blocks incoming, blocking incoming",
        "firewall ufw incoming connections connection traffic block blocks blocking protected protect come comes running run enabled active turned switch switched off state status behind installed",
    ),
    about(
        "how busy is the cpu",
        "cpu, processor, loaded machine, loaded computer, loaded laptop, loaded system, cpu now, cpu usage",
        "cpu processor busy load loaded usage used use using work working works hard percent percentage doing idle maxed power much heavily under full free",
    ),
    about(
        "how much swap is used",
        "swapping, much swap, swap used, swap use, swap size, big swap, swap space, have swap, in swap, into swap, any swap, swap left, swap full, swap free",
        "swap swapping used use space size big left full free run file partition memory gb",
    ),
    about(
        "what percent of my ram is used",
        "ram percent, memory percent, ram percentage, memory percentage, ram full, memory full, much ram, much memory, ram used, memory used",
        "ram memory percent percentage full used use using free left taken share",
    ),
    about(
        "which drives are connected",
        "drives, disks, usb stick, usb drive, external drive, external disk, flash drive, thumb drive, memory stick, sd card, external ssd, external hard drive",
        "drives disks drive disk usb stick external flash thumb memory sd card ssd hard ssds connected plugged attached inside mounted detected detect recognized recognised recognize show shows \
         showing found see list all many work works working",
    ),
    about(
        "is my disk encrypted",
        "encrypted, encrypt, encryption, luks, somebody steals, someone steals, thief, stolen",
        "encrypted encrypt encryption luks drive disk data files file everything full hard whole safe somebody someone steals steal thief read gets stolen protected home folder ssd",
    ),
    about(
        "is my battery healthy",
        "battery health, battery healthy, battery worn, battery wear, battery bad, battery condition, battery cycles, charge cycles, battery shape, battery degraded, new battery, battery hold, \
         battery old, replace battery, battery original, good battery still, battery charged times, battery capacity, battery lost",
        "battery health healthy worn wear bad gone condition cycles cycle charge charges charged shape degraded hold holds old replace replaced capacity original percent percentage lost life state \
         compared count through went going dying",
    ),
    about(
        "which update channel am i on",
        "channel, stable updates, beta updates, edge updates, stable edge, edge version, rc updates, beta version, stable version, on edge, on stable, testing updates",
        "channel update updates release stable edge beta rc dev version or getting testing branch",
    ),
    about(
        "when did i last update",
        "last update, last updated, last upgrade, last upgraded, when update, when updated, since updated, since update, update week, update month, updated week, updated month, updated recently, \
         old update, update recently, updated lately",
        "last update updated upgrade upgraded updates since week month year recently old date day latest days ago",
    ),
    about(
        "which snapshots do i have",
        "snapshot, snapshots, restore point, restore points, backup go back, before update go back, before last update, system backup",
        "snapshot snapshots restore point points backup backups go going back before update last latest newest list all made make taken exist old older version roll many undo",
    ),
    about(
        "what language is the system in",
        "language system, language omarchy, language computer, language laptop, language desktop, language menu, display language, language display, interface language, set english, omarchy english, omarchy german, \
         omarchy spanish, omarchy french, menu english, system english, language english",
        "language display menu menus interface use uses using english german spanish french italian dutch portuguese",
    ),
    about(
        "can this laptop hibernate",
        "hibernate, hibernation",
        "hibernate hibernation hibernating work works working available enabled supported support possible turned off state status able",
    ),
    about(
        "what happens when i close the lid",
        "lid, close laptop, shut laptop, closing laptop, shutting laptop, closed laptop, fold laptop",
        "lid close closed closing closes shut shutting fold laptop sleep sleeps asleep suspend suspends lock locks stay stays awake keep keeps running run going off turn turns music playing play \
         downloads download downloading safe while when then after continue go lid's",
    ),
    about(
        "is a fingerprint set up",
        "fingerprint, fingerprints, finger, fingers, thumb",
        "fingerprint fingerprints finger fingers thumb registered register enrolled saved save reader sensor scanner login unlock log sign into state status work works working enabled configured many turned on",
    ),
    about(
        "which printers do i have",
        "printer, printers",
        "printer printers anyone anybody someone somebody ever default use used uses list all find found added add available print installed selected",
    ),
    about(
        "what ai agent is the default",
        "ai default, agent default, ai agent, coding agent, ai use, ai assistant, which ai, what ai",
        "ai agent assistant coding default opens picked use uses using model state",
    ),
    about(
        "which dictation tool is set up",
        "dictation, voice typing, speech text, voice text, voice into text",
        "dictation voice typing speech text into handles app tool program run runs use uses using turns ready installed install working works default backend engine work",
    ),
    about(
        "what is my default file manager",
        "file manager, files app, file browser, file explorer, opens folders, opens folder, open folder, folders open, shows files, opens files, nautilus",
        "file files manager app program browser explorer opens open folder folders default use uses using shows nautilus",
    ),
    about(
        "where is the hyprland config",
        "hyprland config, hyprland configuration, hyprland settings, config folder, config file, config files, configuration files, dotfiles, file shortcuts, file keybindings, file monitors, path config, keep bindings, keep shortcuts, keep keybindings, \
         file edit, omarchy configuration, settings saved, settings stored, settings kept",
        "hyprland config configuration configs settings folder file files path directory dotfiles shortcuts keybindings bindings key monitors monitor holds hold edit keep keeps store stores stored saved kept \
         live lives located location hidden",
    ),
    about(
        "what icon themes do i have",
        "icon sets, icon packs, icon themes, other icons, more icons, switch icons, choose icons",
        "icon icons sets packs themes other more switch choose pick list all installed available change use",
    ),
    about("what icon theme am i using", "icons, icon theme, icon pack, icon set", "icon icons theme pack set use using used choose chose chosen picked looking active selected"),
    about(
        "what layout does this workspace have",
        "workspace tiling, workspace layout, workspace floating, scrolling workspace, scrolling layout, tiling layout, windows laid, layout workspace, tiling mode, current layout, window layout, layout here, \
         windows arranged",
        "workspace tiling tiled floating layout scrolling dwindle mode laid arranged windows window use uses using used or",
    ),
    about(
        "is my screen mirrored",
        "screen mirrored, display mirrored, monitor mirrored, mirroring, screens mirrored, mirrored, monitors same, screens same, displays same, projector same, tv same, screen copy, screen duplicated, screen cloned",
        "screen screens display displays monitor monitors mirrored mirroring external second other same show shows showing both two active off tv projector copy picture duplicated cloned",
    ),
    about(
        "is my screen rotated",
        "screen rotated, screen turned, screen turn, screen upside, screen orientation, screen oriented, monitor turned, monitor rotated, display rotated, display portrait, screen portrait, monitor portrait, \
         screen landscape, monitor landscape, display orientation, monitor orientation, screen sideways, monitor upside, monitor sideways",
        "screen display monitor rotated turned turn upside orientation oriented portrait landscape sideways second external other way flipped mode",
    ),
    about(
        "which monitor am i on",
        "name monitor, name screen, name display, screen cursor, monitor cursor, screen i on, display i on, monitor i on, screen called, monitor called, display called, screen active, monitor active, \
         screen focus, monitor focus, which display i, which screen i, which monitor i",
        "screen display monitor cursor mouse active focus focused",
    ),
    about(
        "is this window floating",
        "window floating, window pinned, window tiled, window tiling, has focus, window focus, app focus, gets typing, window float, title window",
        "window app program floating pinned tiled tiling focus focused typing keyboard full screen title float or",
    ),
    about(
        "what is in the scratchpad",
        "scratchpad",
        "scratchpad leave left put hiding hidden contents content inside windows window apps app empty notes note terminal browser stuff",
    ),
    about(
        "when does the night light come on",
        "night light come, night light start, night light schedule, night light itself, night light hours, screen warm, screen orange, turn orange, turns orange, night light times, night light go, \
         night light scheduled, night light automatic, night light automatically, night light switch, night light turn, screen yellow, nightlight start, nightlight schedule, when night light",
        "night light nightlight switch screen warm orange yellow come comes start starts schedule scheduled hours itself automatic automatically go goes off turn turns evening end ends stop own times day",
    ),
    about(
        "how long are notifications kept",
        "notifications kept, notifications deleted, notifications saved, notifications stay, notifications disappear, notifications go back, history clear, notification history, notifications last week, \
         notifications expire, alerts saved, alerts kept, notifications keep, alerts stay, notifications removed, notifications gone, week's notifications, yesterday's notifications",
        "notification notifications alerts alert old history kept keep deleted saved stay disappear far back go clear itself days last week's yesterday's week expire removed gone hours",
    ),
    about("how many notifications did i miss", "many notifications, many alerts, number notifications, number alerts", "notification notifications alerts missed miss unread waiting number yesterday"),
    about(
        "does do not disturb delete my notifications",
        "disturb delete, disturb lose, disturb notifications, disturb missed, dnd delete, dnd lose, dnd notifications, dnd missed, disturb messages, dnd messages, disturb alerts, dnd alerts, silent notifications, \
         silent messages, notifications silent, disturb deletes",
        "disturb dnd silent mode delete deletes lose loses lost notifications messages alerts missed miss save saved keep kept throw away go after while during later read gone stay",
    ),
    about(
        "what touchpad gestures are there",
        "gestures, gesture, swiping, swipe fingers, three fingers, four fingers, three finger, four finger, finger swipe",
        "gestures gesture swipe swiping swipes three four two fingers finger touchpad trackpad use used work works list left right touch my able",
    ),
    about("which shell plugins are on", "plugins, plugin, add-ons bar, addons bar", "plugins plugin add-ons addons add added turn shell bar enabled active installed running list all off"),
    about(
        "do i have a webcam",
        "webcam, camera",
        "webcam camera usb used use connected plugged detected found work works working built-in recognized see",
    ),
    about(
        "which city is the weather for",
        "weather city, weather place, weather town, weather location, weather think, forecast city, forecast town, forecast location, whose weather, weather here right, weather showing, weather from, forecast place, weather that here",
        "weather forecast city place town location think live lives showing shows show whose right wrong use uses coming come",
    ),
];

/// A question that a card takes for the same thing, when all words of this one are
/// known to go with it.
pub fn asked(text: &str) -> Option<&'static str> {
    const ASKS: &str = "what what's whats which who where where's when how is are am do does did has have can could will would if";
    let text = text
        .replace("wi-fi", "wifi")
        .replace("do not disturb", "disturb")
        .replace("track pad", "trackpad")
        .replace("scratch pad", "scratchpad");
    let said: Vec<&str> = text.split([' ', ',', '/']).filter(|word| !word.is_empty()).collect();
    if said.len() < 2 || said.len() > 14 {
        return None;
    }
    let in_list = |list: &str, word: &str| list.split_whitespace().any(|one| one == word);
    // "Tailscale state" and "hibernation or not" ask as well.
    let asks = in_list(ASKS, said[0]) || in_list("state status now list contents", said[said.len() - 1]) || text.ends_with(" or not");
    let fits = |about: &&About| {
        let needed = |entry: &str| entry.split(' ').all(|word| said.contains(&word)) && (asks || entry.contains(' '));
        let named = |word: &str| about.needs.split(", ").any(|entry| needed(entry) && in_list(entry, word));
        about.needs.split(", ").any(needed) && said.iter().all(|word| in_list(IDLE, word) || in_list(about.with, word) || named(word))
    };
    // "How do I swap windows" is about the way to do it.
    let is_way = matches!(said[..], ["how", "do" | "can" | "would" | "should" | "to", ..] | ["where", "do" | "can", ..] | ["what", "if", ..]);
    // What a firewall is or does is nothing that this computer can tell.
    let is_what = matches!(said[..], ["what" | "what's" | "whats", "a" | "an", ..] | ["what", _, "a" | "an", ..]) || [" mean", " means"].iter().any(|end| text.ends_with(end));
    ABOUT.iter().find(fits).filter(|_| !is_way && !is_what).map(|about| about.way)
}

/// The place that "the weather should be for Lisbon" and "use Lisbon for the weather"
/// want, when it is the place to stay and not a question about the weather there.
pub fn weather_wanted(text: &str) -> Option<&str> {
    const STAYS: &[&str] = &[" from now on", " in the bar", " by default", " as the default", " all the time", " always", " in the weather widget", " instead"];
    const USES: &[&str] = &[" for the weather widget", " for the weather", " for my weather", " as the weather city", " as the weather place", " as the weather location", " as my weather city", " as my weather location"];
    let text = text.strip_suffix(" please").unwrap_or(text);
    let place = if let Some(rest) = text.strip_prefix("use ") {
        USES.iter().find_map(|end| rest.strip_suffix(end))?
    } else if let Some(rest) = ["the weather should be ", "the weather widget should be ", "my weather should be ", "the forecast should be ", "the weather should show "].iter().find_map(|start| text.strip_prefix(start)) {
        rest
    } else {
        let front = STAYS.iter().find_map(|end| text.strip_suffix(end))?;
        let front = ["show me ", "show ", "always show ", "display ", "i want ", "put "].iter().find_map(|start| front.strip_prefix(start)).unwrap_or(front);
        front.strip_prefix("the ").unwrap_or(front).strip_prefix("weather ")?
    };
    let place = ["for ", "of ", "in ", "from "].iter().find_map(|start| place.strip_prefix(start)).unwrap_or(place).trim();
    let is_here = ["here", "my", "where", "this", "me", "off", "on", "today", "tomorrow", "the"].iter().any(|word| place.split(' ').next() == Some(word));
    (!place.is_empty() && !is_here && place.split(' ').count() <= 4).then_some(place)
}

/// The app that "is gimp installed" and "did I install gimp" ask about, and the one of
/// "what version of gimp is this". Who asks about the version of Omarchy has its card.
pub fn app_asked(text: &str) -> Option<String> {
    const SELF: &str = "omarchy makase kernel linux system this os it computer laptop arch update updates version";
    const ENDS: &str = "here on this my computer laptop machine pc already yet now right is do i have got run running using am installed the a an";
    let said: Vec<&str> = text.split_whitespace().collect();
    let has = |list: &str, word: &str| list.split_whitespace().any(|one| one == word);
    let rest: &[&str] = match &said[..] {
        ["is" | "are", rest @ ..] if rest.contains(&"installed") => &rest[..rest.iter().position(|word| *word == "installed")?],
        ["do" | "did" | "have" | "has", "i" | "we" | "you", rest @ ..] if rest.contains(&"installed") || rest.contains(&"install") => rest,
        ["what" | "which", "version", "of", rest @ ..] => rest,
        ["what" | "which", rest @ .., "version", "is" | "do" | "am" | "have", _] | ["what" | "which", rest @ .., "version", "is" | "do" | "am" | "have", _, _] => rest,
        ["the", "version", "number", "of", rest @ ..] | ["version", "of", rest @ ..] => rest,
        [rest @ .., "version", "number"] => rest,
        _ => return None,
    };
    let first = rest.iter().position(|word| !has("the my a an already got have install installed", word))?;
    let rest = &rest[first..];
    let end = rest.iter().rposition(|word| !has(ENDS, word))? + 1;
    let name = &rest[..end];
    let is_name = name.len() <= 3
        && !name
            .iter()
            .any(|word| has(SELF, word) || has("any some anything something everything all installed install with for when", word));
    is_name.then(|| name.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::tests::Kit;
    use crate::cards::Read;
    use crate::reader;

    #[test]
    fn every_way_to_ask_is_taken_by_a_card() {
        for about in ABOUT {
            let read = reader::read(about.way, &Kit::new().here());
            let is_told = matches!(&read, Read::One(reading) if reading.card.is_some_and(|card| card.id.starts_with("ask.")));
            assert!(is_told, "{}", about.way);
        }
    }

    #[test]
    fn a_question_is_known_by_its_words() {
        for (text, way) in [
            ("did it run into swap", "how much swap is used"),
            ("router login address", "what is the ip of my router"),
            ("am i on a cable or on wi-fi", "is the ethernet cable plugged in"),
            ("can i close the lid and keep the music on", "what happens when i close the lid"),
            ("how good is my battery still", "is my battery healthy"),
            ("does it turn orange in the evening", "when does the night light come on"),
            ("will i still see what i missed in dnd", "does do not disturb delete my notifications"),
        ] {
            assert_eq!(asked(text), Some(way), "{text}");
        }
    }

    #[test]
    fn a_word_too_many_is_about_another_thing() {
        for text in [
            "how do i swap windows",
            "turn the firewall off",
            "set up my printer",
            "router",
            "firewall",
            "is the cable of my lamp plugged in",
            "what icons should i draw for my website",
            "which plugins does firefox have",
            "how long is the lid of a jar",
            "close the lid",
            "how do i pair my headphones",
            "what language should i learn",
            "is my camera bag here",
            "who is at the gateway arch",
            "what is a mac address",
            "what does a firewall do",
        ] {
            assert_eq!(asked(text), None, "{text}");
        }
    }

    #[test]
    fn the_place_to_stay_is_not_the_one_of_a_question() {
        for (text, place) in [
            ("the weather should be for lisbon", Some("lisbon")),
            ("show the weather of oslo from now on", Some("oslo")),
            ("weather for paris in the bar", Some("paris")),
            ("use new york for the weather", Some("new york")),
            ("show the weather in the bar", None),
            ("weather in lisbon", None),
            ("use my location for the weather", None),
            ("the weather should be here", None),
        ] {
            assert_eq!(weather_wanted(text), place, "{text}");
        }
    }

    #[test]
    fn an_app_is_asked_about_by_its_name() {
        for (text, app) in [
            ("is gimp installed", Some("gimp")),
            ("is visual studio code installed yet", Some("visual studio code")),
            ("did i already install blender", Some("blender")),
            ("do i have steam installed here", Some("steam")),
            ("what version of blender do i have", Some("blender")),
            ("which hyprland version is this", Some("hyprland")),
            ("firefox version number", Some("firefox")),
            ("what version of omarchy is this", None),
            ("what version is this", None),
            ("is anything installed", None),
            ("do i have updates installed", None),
        ] {
            assert_eq!(app_asked(text).as_deref(), app, "{text}");
        }
    }
}
