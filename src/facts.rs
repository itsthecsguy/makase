//! Answers to questions about the computer and a few about the world.
//!
//! The cards are in `src/cards/questions.rs`. Each is a `How::Tell` and runs
//! nothing that changes something.
//!
//! An answer is read at the moment it is asked for and kept nowhere. What
//! somebody else wrote, such as the name of a network or a message, is shown
//! without letters that nobody sees.

use crate::cards::{Read, Value as Filled};
use crate::clock;
use crate::days;
use crate::deed::{Deed, Done, Planned, Told};
use crate::grammar::Lists;
use crate::hypr::WindowId;
use crate::journal::{self, Back};
use crate::media::clean;
use crate::request::spoken_minutes;
use crate::slot::Took;
use crate::state::{no_other_screen, Desktop, Topic};
use crate::sums;
use crate::switch::{flag, Switch};
use crate::system::{words, Output, Paths, System};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

mod here;

/// Cities that are no time zone, and countries. Two columns with tabs: name, zone.
const CITIES: &str = include_str!("data/cities.tsv");

/// Ways to say a city, for the checks.
pub const SAMPLES: &[&str] = &["tokyo", "new york"];

/// The questions that are answered only after Enter, because the answer is
/// private or takes long. Each has what the box says before Enter and while it
/// waits. What is private has `Told::secret` as well.
const ON_ENTER: &[(&str, &str, &str)] = &[
    // Omarchy asks the second one only when its settings have no place.
    (
        "ask.weather",
        "Press Enter to ask wttr.in for the weather, and geo.omarchy.org for the place if none is set.",
        "Asking for the weather",
    ),
    (
        "ask.weather_place",
        "Press Enter to see where the weather is for. If no place is set, that asks geo.omarchy.org.",
        "Looking for the place",
    ),
    ("ask.updates", "Press Enter to look for updates. That takes a few seconds.", "Looking for updates"),
    ("ask.wifi_password", "Press Enter to see the Wi-Fi password.", "Reading the password"),
    ("ask.notification", "Press Enter to see the last notification.", "Reading the last notification"),
    #[cfg(test)]
    ("test.secret", "Press Enter to see the test word.", "Reading the test word"),
];

/// What a request that is still typed gets in place of such an answer. `None`
/// for any other. The box sends the request again once Enter is pressed, and
/// shows the words of `on_enter` until the answer is there.
pub fn on_enter(read: &Read) -> Option<Value> {
    let Read::One(reading) = read else { return None };
    let card = reading.card?;
    let (_, before, waits) = ON_ENTER.iter().find(|(id, ..)| *id == card.id)?;
    let mut event = crate::answer::answer(before);
    event["on_enter"] = json!(waits);
    Some(event)
}

/// Where Linux keeps the time zones, one file each, and the list of them.
const ZONES: &str = "/usr/share/zoneinfo";

/// "tokyo", "new york". The id is a time zone, such as `Asia/Tokyo`. It is
/// called for every run of up to eight words, also while somebody types.
///
/// Two cities with one name, such as Birmingham, are asked about.
pub fn city(words: &[&str]) -> Took {
    // "London and Tokyo" are both told.
    if let Some(at) = words.iter().position(|word| *word == "and") {
        // "In Los Angeles and in London".
        let rest = &words[at + 1..];
        let rest = rest.strip_prefix(&["in"]).or_else(|| rest.strip_prefix(&["over", "in"])).unwrap_or(rest);
        return match (city(&words[..at]), city(rest)) {
            (Took::Yes(one), Took::Yes(other)) if !one.id.contains(',') && !other.id.contains(',') => Took::Yes(Filled {
                id: format!("{},{}", one.id, other.id),
                says: format!("{} and {}", one.says, other.says),
            }),
            _ => Took::No,
        };
    }
    let name = folded(&words.join(" "));
    let found = cities().get(&name).map_or(&[][..], Vec::as_slice);
    let value = |says: String, zone: &str| Filled { id: zone.into(), says };
    if let Some((country, _, city)) = WIDE.iter().find(|(country, ..)| found.is_empty() && is_called(country, &name)) {
        return Took::Says(format!("There are several time zones in {country}. Name a city, such as {city}."));
    }
    match found {
        [] => in_country(words).map_or(Took::No, |(name, zone)| Took::Yes(value(name, &zone))),
        [(name, zone)] => Took::Yes(value(name.clone(), zone)),
        several => Took::Which(several.iter().map(|(name, zone)| value(format!("{name}, {zone}"), zone)).collect()),
    }
}

/// Countries with more than one time zone: the name, the start of its zones and a
/// city for an example.
const WIDE: &[(&str, &str, &str)] = &[
    ("Australia", "Australia/", "Sydney"),
    ("the USA", "America/", "New York"),
    ("the US", "America/", "New York"),
    ("America", "America/", "New York"),
    ("the United States", "America/", "New York"),
    ("Canada", "America/", "Toronto"),
    ("Brazil", "America/", "Sao Paulo"),
    ("Mexico", "America/", "Mexico City"),
    ("Russia", "Europe/", "Moscow"),
];

/// A country is the same one with "the" in front and without.
fn is_called(country: &str, name: &str) -> bool {
    folded(country).trim_start_matches("the ") == name.trim_start_matches("the ")
}

/// "Paris France", "Chicago Illinois" and "Sydney Australia": a city, and behind it
/// the country or the state it is in.
fn in_country(words: &[&str]) -> Option<(String, String)> {
    (1..words.len()).find_map(|at| {
        let (city, place) = (folded(&words[..at].join(" ")), folded(&words[at..].join(" ")));
        let places = cities().get(&place).map_or(&[][..], Vec::as_slice);
        let wide = WIDE.iter().find(|(name, ..)| is_called(name, &place)).map(|(_, start, _)| *start);
        let is_there = |zone: &str| places.iter().any(|(_, other)| other == zone) || wide.is_some_and(|start| zone.starts_with(start));
        let mut found = cities().get(city.trim_end_matches(','))?.iter().filter(|(_, zone)| is_there(zone));
        found.next().filter(|_| found.next().is_none()).cloned()
    })
}

/// Each name as `folded` gives it, with the ways to write it and its zone.
type Cities = HashMap<String, Vec<(String, String)>>;

/// Zones with the name of an island or a small place that is a word as well.
/// "Wake time" is an alarm and "Christmas time" is no place. `CITIES` has the
/// islands with their full names.
const WORDS: &[&str] = &["Wake", "Midway", "Easter", "Christmas", "Canary", "Center", "Troll", "Oral", "Resolute"];

/// The cities of the zones on this disk and the ones of `CITIES`, read once. A
/// zone that is not on the disk is left out, because `date` takes a wrong one
/// for UTC and says nothing.
fn cities() -> &'static Cities {
    static CITY: OnceLock<Cities> = OnceLock::new();
    CITY.get_or_init(|| {
        let list = std::fs::read_to_string(Path::new(ZONES).join("zone.tab")).unwrap_or_default();
        let on_disk = list.lines().filter(|line| !line.starts_with('#')).filter_map(|line| line.split('\t').nth(2));
        let on_disk = on_disk.map(|zone| (zone.rsplit('/').next().unwrap_or(zone).replace('_', " "), zone.to_string()));
        let on_disk = on_disk.filter(|(name, _)| !WORDS.contains(&name.as_str()));
        let more = CITIES.lines().filter(|line| !line.starts_with('#')).filter_map(|line| line.split_once('\t'));
        let mut all = Cities::new();
        for (name, zone) in on_disk.chain(more.map(|(name, zone)| (name.to_string(), zone.to_string()))) {
            let same = all.entry(folded(&name)).or_default();
            if is_zone(&zone) && !same.iter().any(|(_, other)| *other == zone) {
                same.push((name, zone));
            }
        }
        all
    })
}

/// A name as it is compared: in small letters, with plain ones for those with a
/// mark, and a space for a dash.
fn folded(name: &str) -> String {
    let plain = |c: char| match c {
        '\u{e0}'..='\u{e5}' => 'a',
        '\u{e7}' => 'c',
        '\u{e8}'..='\u{eb}' => 'e',
        '\u{ec}'..='\u{ef}' => 'i',
        '\u{f1}' | '\u{144}' => 'n',
        '\u{f2}'..='\u{f6}' | '\u{f8}' => 'o',
        '\u{f9}'..='\u{fc}' => 'u',
        '-' => ' ',
        other => other,
    };
    name.to_lowercase().chars().filter(|c| !matches!(c, '.' | '\'' | '\u{2019}')).map(plain).collect()
}

/// True for the name of a time zone on this disk. It becomes part of a path.
fn is_zone(zone: &str) -> bool {
    let is_name = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"_-+".contains(&byte));
    zone.split('/').all(is_name) && Path::new(ZONES).join(zone).is_file()
}

fn unknown<T>(deed: &Deed) -> Result<T, String> {
    Err(format!("`{}` is no question Makase answers", deed.card.id))
}

pub fn tell(deed: &Deed, sys: &dyn System, paths: &Paths) -> Result<Told, String> {
    let given = deed.with.first().map_or("", String::as_str);
    let text = match deed.card.id {
        "ask.weather" => weather(sys)?,
        "ask.disk" => disk(sys, paths)?,
        "ask.memory" => memory(sys)?,
        "ask.graphics" => graphics(sys)?,
        "ask.address" => address(sys)?,
        "ask.wifi" => wifi(sys, paths)?,
        "ask.wifi_password" => wifi_password(sys)?,
        // Two cities have a comma between them.
        "ask.city" => given.split(',').map(|zone| time_in(zone, sys)).collect::<Result<Vec<_>, _>>()?.join(" "),
        "ask.time_here" | "ask.time_there" => time_as(given, deed.with.get(1).map_or("", String::as_str), deed.card.id == "ask.time_here", sys)?,
        "ask.notification" => last_notification(paths, journal::now()),
        "ask.heat" => heat(sys)?,
        "ask.uptime" => uptime(sys, journal::now())?,
        "ask.processor" => processor(sys)?,
        "ask.name" => name(sys)?,
        "ask.model" => model(sys)?,
        "ask.parts" => inside(sys)?,
        "ask.kernel" => kernel(sys)?,
        "ask.zone" => zone(sys)?,
        "ask.output" => sound_goes(sys)?,
        "ask.input" => sound_comes(sys)?,
        "ask.devices" => devices(sys)?,
        "ask.screens" => screens(sys, paths)?,
        "ask.updates" => updates(sys)?,
        "ask.day" => days::answer(given).ok_or("that is no day Makase can count to")?,
        "ask.sum" => sums::answer(given).ok_or("that is no sum Makase can work out")?,
        _ => here::tell(deed.card, given, sys, paths).unwrap_or_else(|| unknown(deed))?,
    };
    Ok(Told {
        text,
        secret: matches!(deed.card.id, "ask.wifi_password" | "ask.notification"),
    })
}

/// What a command says that only reads something. `None` if it did not work.
fn read(program: &str, args: &[&str], sys: &dyn System) -> Option<String> {
    sys.ask(program, &words(args)).ok().filter(|out| out.ok).map(|out| out.stdout)
}

/// Omarchy's own line, in the language of the desktop. It asks wttr.in for the
/// place in its settings, or for the one that geo.omarchy.org takes the computer
/// to be in. It knows how it is now and nothing about later. When it fails it
/// does not say which of the two gave no answer.
fn weather(sys: &dyn System) -> Result<String, String> {
    let out = sys.ask("omarchy-weather-status", &[]).map_err(|_| "Makase could not ask Omarchy for the weather.")?;
    Ok(match clean(&one_spaced(&out.stdout)).as_str() {
        line if out.ok && !line.is_empty() => format!("Now: {line}, from wttr.in."),
        _ => "Omarchy got no weather. Is this computer online?".into(),
    })
}

/// Room as the file manager counts it, a GB being a thousand million bytes. The
/// home folder is named as well when it is on a disk of its own.
fn disk(sys: &dyn System, paths: &Paths) -> Result<String, String> {
    const NO: &str = "Makase could not read how full the disk is.";
    let home = paths.home.to_string_lossy();
    let said = read("df", &["-B1", "--output=avail,size,pcent", "/", &home], sys).ok_or(NO)?;
    let row = |line: &str| {
        let mut columns = line.split_whitespace();
        let mut number = || columns.next()?.trim_end_matches('%').parse::<f64>().ok();
        let (left, all, full) = (number()?, number()?, number()?);
        let size = |bytes: f64| if bytes < 1e12 { amount(bytes / 1e9, "GB") } else { amount(bytes / 1e12, "TB") };
        Some((format!("{} of {}", size(left), size(all)), full))
    };
    let rows: Vec<(String, f64)> = said.lines().skip(1).filter_map(row).collect();
    Ok(match &rows[..] {
        [] => return Err(NO.into()),
        [(room, full), rest @ ..] => match rest.first().filter(|home| **home != rows[0]) {
            None => format!("{room} on the disk is free. It is {full}% full."),
            Some((home, _)) => format!("{room} is free for the system, and {home} for your home folder."),
        },
    })
}

/// Memory as it is sold and as Omarchy counts it, a GB being 1024 times 1024
/// times 1024 bytes.
fn memory(sys: &dyn System) -> Result<String, String> {
    // All, used, free, shared, kept for files, and what a program could get. The
    // words around them are in the language of the desktop.
    let said = read("free", &["-b"], sys);
    let numbers = said
        .as_deref()
        .and_then(|said| said.lines().nth(1))
        .map(|line| line.split_whitespace().filter_map(|word| word.parse::<f64>().ok()).collect());
    let numbers: Vec<f64> = numbers.unwrap_or_default();
    let [all, .., left] = numbers[..] else {
        return Err("Makase could not read how much memory is free.".into());
    };
    let size = |bytes: f64| amount(bytes / f64::from(1 << 30), "GB");
    Ok(format!(
        "{} of {} of memory is free. {:.0}% is in use.",
        size(left),
        size(all),
        100.0 * (1.0 - left / all.max(1.0))
    ))
}

/// `3.7 GB` and `33 GB`.
fn amount(number: f64, unit: &str) -> String {
    let text = if number < 9.95 { format!("{number:.1}") } else { format!("{number:.0}") };
    format!("{} {unit}", text.strip_suffix(".0").unwrap_or(&text))
}

fn graphics(sys: &dyn System) -> Result<String, String> {
    const KINDS: &[&str] = &["VGA compatible controller", "3D controller", "Display controller"];
    let said = read("lspci", &[], sys).ok_or("Makase could not read which graphics chip this computer has.")?;
    // `00:02.0 VGA compatible controller: Intel Corporation UHD Graphics (rev 07)`
    let name = |line: &str| {
        let (kind, name) = line.split_once(' ')?.1.split_once(": ")?;
        let name = name.rsplit_once(" (rev ").map_or(name, |(name, _)| name);
        KINDS.contains(&kind).then(|| clean(name))
    };
    let names: Vec<String> = said.lines().filter_map(name).collect();
    Ok(match &names[..] {
        [] => "Makase found no graphics chip with a name.".into(),
        [one] => format!("The graphics chip is {one}."),
        several => format!("This computer has {} graphics chips: {}.", several.len(), several.join(" and ")),
    })
}

/// Every sensor has a folder here, and none has a number higher than this in practice.
const SENSORS: usize = 64;

/// What the sensors of the kernel say. Each has a name, and its first number is the
/// warmest spot of what it is for, in thousandths of a degree.
fn heat(sys: &dyn System) -> Result<String, String> {
    const PROCESSOR: &[&str] = &["coretemp", "k10temp", "zenpower", "cpu_thermal", "cpu-thermal", "x86_pkg_temp", "macsmc_hwmon"];
    const GRAPHICS: &[&str] = &["amdgpu", "radeon", "nouveau", "xe", "i915"];
    // Somewhere on the board.
    const BOARD: &[&str] = &["acpitz", "thinkpad", "dell_smm", "asus", "framework_laptop", "cros_ec", "soc_thermal"];
    let folders = (0..SENSORS).flat_map(|n| ["name", "temp1_input"].map(|file| format!("/sys/class/hwmon/hwmon{n}/{file}")));
    let args: Vec<String> = ["-s".to_string(), "-H".into(), String::new()].into_iter().chain(folders).collect();
    // It fails for the folders that are not there, and reads the others.
    let said = sys.ask("grep", &args).map(|out| out.stdout).unwrap_or_default();
    let file = |folder: &str, file: &str| said.lines().find_map(|line| line.strip_prefix(&format!("{folder}/{file}:"))).map(str::trim);
    let warmest = |names: &[&str]| {
        let all = (0..SENSORS).map(|n| format!("/sys/class/hwmon/hwmon{n}"));
        let of_these = all.filter(|folder| file(folder, "name").is_some_and(|name| names.contains(&name)));
        // A sensor that sleeps says 0 or less.
        of_these
            .filter_map(|folder| file(&folder, "temp1_input")?.parse::<i64>().ok())
            .filter(|heat| (1_000..150_000).contains(heat))
            .max()
    };
    let shown = |heat: i64| {
        let heat = heat as f64 / 1000.0;
        format!("{heat:.0} \u{b0}C, which is {:.0} \u{b0}F", heat * 1.8 + 32.0)
    };
    let hot = |heat: i64| if heat >= 90_000 { " That is hot." } else { "" };
    Ok(match (warmest(PROCESSOR), warmest(GRAPHICS), warmest(BOARD)) {
        (Some(cpu), Some(gpu), _) => format!(
            "The processor is at {}. The graphics chip is at {:.0} \u{b0}C.{}",
            shown(cpu),
            gpu as f64 / 1000.0,
            hot(cpu.max(gpu))
        ),
        (Some(cpu), None, _) => format!("The processor is at {}.{}", shown(cpu), hot(cpu)),
        (None, _, Some(board)) => format!("The inside of this computer is at {}.{}", shown(board), hot(board)),
        (None, Some(gpu), None) => format!("The graphics chip is at {}.{}", shown(gpu), hot(gpu)),
        (None, None, None) => "This computer has no sensor that says how hot it is.".into(),
    })
}

/// How long the computer has been on, with the time it slept.
fn uptime(sys: &dyn System, now: u64) -> Result<String, String> {
    let said = read("cat", &["/proc/uptime"], sys);
    let seconds = said.as_deref().and_then(|said| said.split_whitespace().next()?.parse::<f64>().ok());
    let seconds = seconds.ok_or("Makase could not read how long this computer has been on.")? as u64;
    let long = match seconds / 60 {
        0 => "less than a minute".into(),
        minutes if minutes < 2 * 24 * 60 => spoken_minutes(minutes as u32),
        minutes => format!("{} days", minutes / (24 * 60)),
    };
    let since = clock::wall(now.saturating_sub(seconds)).map_or(String::new(), |wall| format!(", since {}", days::moment(wall)));
    Ok(format!("This computer has been on for {long}{since}."))
}

/// The field of a program that writes one on each line, such as `lscpu`.
fn field<'a>(said: &'a str, name: &str) -> Option<&'a str> {
    said.lines()
        .find_map(|line| line.trim_start().strip_prefix(name)?.strip_prefix(':'))
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn processor(sys: &dyn System) -> Result<String, String> {
    let said = read("env", &["LC_ALL=C", "lscpu"], sys).ok_or("Makase could not read which processor this computer has.")?;
    let number = |name: &str| field(&said, name).and_then(|value| value.parse::<u32>().ok());
    let name = field(&said, "Model name")
        .filter(|name| *name != "-")
        .map_or("The processor".into(), |name| format!("The processor is {}. It", clean(name)));
    let threads = number("CPU(s)").ok_or("Makase could not read which processor this computer has.")?;
    // Some have more than one kind of core, and then this is for the kind named first.
    let cores = number("Core(s) per socket").zip(number("Socket(s)")).map(|(cores, sockets)| cores * sockets);
    Ok(match cores.filter(|cores| (1..=threads).contains(cores)) {
        Some(cores) if cores != threads => format!("{name} has {cores} cores and {threads} threads."),
        _ => format!("{name} has {threads} cores."),
    })
}

/// What the maker wrote into the computer. The files differ: Lenovo has the name in the
/// version and a number in the name, and a computer without a BIOS has only the last.
fn model(sys: &dyn System) -> Result<String, String> {
    const PLACE: &str = "/sys/class/dmi/id";
    const NO_NAME: &[&str] = &[
        "",
        "none",
        "default string",
        "to be filled by o.e.m.",
        "system product name",
        "system version",
        "system manufacturer",
        "not specified",
        "invalid",
        "unknown",
    ];
    let files = ["sys_vendor", "product_name", "product_version"].map(|file| format!("{PLACE}/{file}"));
    let args: Vec<String> = ["-a", "-s", "-H", ""]
        .map(String::from)
        .into_iter()
        .chain(files)
        .chain(["/proc/device-tree/model".into()])
        .collect();
    // It fails for the files that are not there, and reads the others.
    let said = sys.ask("grep", &args).map(|out| out.stdout).unwrap_or_default();
    let file = |name: &str| {
        let line = said.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))?;
        let line = shortened(line, 60);
        (!NO_NAME.contains(&line.to_lowercase().as_str())).then_some(line)
    };
    let dmi = |name: &str| file(&format!("{PLACE}/{name}"));
    let maker = dmi("sys_vendor");
    let is_lenovo = maker.as_ref().is_some_and(|maker| maker.eq_ignore_ascii_case("lenovo"));
    let name = if is_lenovo {
        dmi("product_version").or_else(|| dmi("product_name"))
    } else {
        dmi("product_name")
    };
    let name = name.or_else(|| file("/proc/device-tree/model"));
    let a = |name: &str| if name.starts_with(['A', 'E', 'I', 'O', 'U']) { "an" } else { "a" };
    Ok(match (maker, name) {
        (Some(maker), Some(name)) if !name.to_lowercase().starts_with(&maker.to_lowercase()) => format!("This computer is {} {name} from {maker}.", a(&name)),
        (_, Some(name)) => format!("This computer is {} {name}.", a(&name)),
        (Some(maker), None) => format!("This computer is from {maker}. It does not say which model."),
        (None, None) => "This computer does not say which model it is.".into(),
    })
}

/// What is in the computer, in one answer. What cannot be read is left out.
fn inside(sys: &dyn System) -> Result<String, String> {
    let all = [model(sys), processor(sys), memory(sys), graphics(sys)];
    let all: Vec<String> = all.into_iter().filter_map(Result::ok).collect();
    if all.is_empty() {
        return Err("Makase could not read what is in this computer.".into());
    }
    Ok(all.join(" "))
}

fn name(sys: &dyn System) -> Result<String, String> {
    let line = |program: &str, arg: &str| read(program, &[arg], sys).map(|said| clean(said.trim())).filter(|name| !name.is_empty());
    let name = line("uname", "-n").ok_or("Makase could not read the name of this computer.")?;
    Ok(match line("id", "-un") {
        Some(user) => format!("This computer is called {name}, and you are signed in as {user}."),
        None => format!("This computer is called {name}."),
    })
}

fn kernel(sys: &dyn System) -> Result<String, String> {
    let said = read("uname", &["-r"], sys).map(|said| clean(said.trim())).filter(|said| !said.is_empty());
    Ok(format!("The kernel is Linux {}.", said.ok_or("Makase could not read the version of the kernel.")?))
}

fn zone(sys: &dyn System) -> Result<String, String> {
    let said = read("timedatectl", &["show", "--property=Timezone", "--value"], sys).map(|said| said.trim().to_string());
    let zone = said.filter(|zone| is_zone(zone)).ok_or("Makase could not read the time zone.")?;
    Ok(format!("This computer is in the time zone {zone}, {}.", from_utc(clock::ahead(journal::now()))))
}

/// "2 hours ahead of UTC".
fn from_utc(ahead: i64) -> String {
    match ahead / 60 {
        0 => "the same as UTC".into(),
        minutes => format!("{} {} UTC", spoken_minutes(minutes.unsigned_abs() as u32), if minutes > 0 { "ahead of" } else { "behind" }),
    }
}

/// What the sound server calls one of its ends.
fn sound_end(kind: &str, sys: &dyn System) -> Option<String> {
    let name = read("pactl", &[&format!("get-default-{kind}")], sys)?;
    let all = read("env", &["LC_ALL=C", "pactl", "-f", "json", "list", &format!("{kind}s")], sys)?;
    let all: Vec<Value> = serde_json::from_str(&all).ok()?;
    let one = all.iter().find(|one| one["name"] == name.trim())?;
    let text = |value: &Value| value.as_str().map(clean).filter(|text| !text.is_empty() && text != "(null)");
    // The plug in use says more: "Headphones" and "Speaker" are one sound card.
    let port = one["ports"].as_array().and_then(|ports| ports.iter().find(|port| port["name"] == one["active_port"]));
    let port = port.and_then(|port| text(&port["description"]));
    let says = text(&one["description"])?;
    Some(port.filter(|port| !says.contains(port.as_str())).map_or(says.clone(), |port| format!("{says}, {port}")))
}

fn sound_goes(sys: &dyn System) -> Result<String, String> {
    let name = sound_end("sink", sys).ok_or("Makase could not read where the sound comes out.")?;
    let muted = if Switch::Speakers.is_on(sys) == Some(true) { " It is muted." } else { "" };
    Ok(format!("The sound comes out of {name}.{muted}"))
}

fn sound_comes(sys: &dyn System) -> Result<String, String> {
    const NONE: &str = "No microphone is connected.";
    let Some(name) = sound_end("source", sys) else {
        // Each output has an input that hears what it plays, and that is none.
        let all = read("env", &["LC_ALL=C", "pactl", "-f", "json", "list", "sources"], sys);
        let all = all.and_then(|all| serde_json::from_str::<Vec<Value>>(&all).ok());
        let is_none = all.is_some_and(|all| all.iter().all(|one| one["name"].as_str().is_some_and(|name| name.ends_with(".monitor"))));
        return is_none.then(|| NONE.into()).ok_or_else(|| "Makase could not read which microphone is in use.".into());
    };
    // Without a microphone it is what the speakers play.
    if name.starts_with("Monitor of ") {
        return Ok(NONE.into());
    }
    let muted = if Switch::Microphone.is_on(sys) == Some(true) { " It is muted." } else { "" };
    Ok(format!("The microphone in use is {name}.{muted}"))
}

/// What is connected over Bluetooth, with the charge of the ones that say it. A
/// cable has no list that a person would know the names in.
fn devices(sys: &dyn System) -> Result<String, String> {
    const CABLE: &str = "Makase cannot tell what is on a cable.";
    if !sys.has_bluetooth() {
        return Ok(format!("This computer has no Bluetooth. {CABLE}"));
    }
    if flag(sys, &["bluetooth", "power", "is-on"]) == Some(false) {
        return Ok(format!("Bluetooth is off, so nothing is connected over it. {CABLE}"));
    }
    let said = read("bluetoothctl", &["devices", "Connected"], sys).ok_or("Makase could not read what is connected over Bluetooth.")?;
    let one = |line: &str| {
        let (address, name) = line.trim().strip_prefix("Device ")?.split_once(' ')?;
        let is_address = address.len() == 17 && address.bytes().all(|byte| byte.is_ascii_hexdigit() || byte == b':');
        let about = is_address.then(|| read("bluetoothctl", &["info", address], sys)).flatten().unwrap_or_default();
        // `Battery Percentage: 0x50 (80)`
        let charge = field(&about, "Battery Percentage")
            .and_then(|charge| charge.split_once('(')?.1.strip_suffix(')'))
            .filter(|charge| charge.parse::<u8>().is_ok());
        let name = shortened(name, 60);
        Some(charge.map_or(name.clone(), |charge| format!("{name} with {charge}% battery")))
    };
    // Each is asked about on its own.
    let all: Vec<String> = said.lines().filter_map(one).take(6).collect();
    Ok(match &all[..] {
        [] => format!("Nothing is connected over Bluetooth. {CABLE}"),
        all => format!("Connected over Bluetooth: {}. {CABLE}", all.join(", ")),
    })
}

fn screens(sys: &dyn System, paths: &Paths) -> Result<String, String> {
    let told = on_desktop(Topic::Resolution, sys, paths).ok_or("Makase could not read which screens are on.")?;
    Ok(format!("{told}{}", no_other_screen(&told)))
}

/// What `state.rs` tells about a topic.
fn on_desktop(topic: Topic, sys: &dyn System, paths: &Paths) -> Option<String> {
    let lists = &Lists::default();
    Desktop { sys, paths, lists }.tells(topic)
}

/// Omarchy's own check. It asks the servers of Arch and Omarchy, and changes nothing.
fn updates(sys: &dyn System) -> Result<String, String> {
    const NO: &str = "Omarchy could not look for updates. Is this computer online?";
    let out = sys.ask("omarchy-update-available", &[]).map_err(|_| "Makase could not ask Omarchy for updates.")?;
    let lines: Vec<&str> = out.stdout.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    Ok(match lines[..] {
        ["Omarchy is up to date"] => "Omarchy is up to date.".into(),
        [] => NO.into(),
        _ if !out.ok => NO.into(),
        // `omarchy 4.6.2-1 -> 4.6.3-1`
        [line] => format!("An update is ready: {}. To install it, type: update omarchy", shortened(line, 80)),
        _ => format!("{} updates are ready. To install them, type: update omarchy", lines.len()),
    })
}

/// The address that this computer has on its own network. The one the internet
/// sees is the router's, and only another computer could tell. A VPN may take
/// all that is sent, and its address is no use to a computer at home.
fn address(sys: &dyn System) -> Result<String, String> {
    // Nothing is sent there. This is how the way to it would start.
    for (kind, far) in [("-4", "1.1.1.1"), ("-6", "2606:4700:4700::1111")] {
        let Ok(out) = sys.ask("ip", &words(&[kind, "-j", "route", "get", far])) else {
            return Err("Makase could not read the address of this computer.".into());
        };
        let said: Value = serde_json::from_str(&out.stdout).unwrap_or_default();
        let Some(address) = said[0]["prefsrc"].as_str().filter(|_| out.ok).map(clean) else {
            continue;
        };
        let all: Value = read("ip", &["-d", "-j", "address"], sys)
            .and_then(|said| serde_json::from_str(&said).ok())
            .unwrap_or_default();
        let all = all.as_array().map_or(&[][..], Vec::as_slice);
        let device = said[0]["dev"].as_str().unwrap_or("");
        if !all.iter().any(|one| one["ifname"] == device && is_tunnel(one)) {
            return Ok(format!("This computer is {address} on its network."));
        }
        return Ok(match all.iter().find_map(|one| own_address(one, kind)) {
            Some(own) => format!("This computer is {own} on its network. A VPN is on, and there it is {address}."),
            None => format!("This computer is {address} on the connection {}.", clean(device)),
        });
    }
    Ok("This computer has no address, because it is on no network.".into())
}

/// True for a device of WireGuard, OpenVPN and the like.
fn is_tunnel(device: &Value) -> bool {
    let kind = device["linkinfo"]["info_kind"].as_str().unwrap_or("");
    ["wireguard", "tun", "ppp"].contains(&kind) || device["link_type"] == "none"
}

/// The address of a Wi-Fi card or a cable. Only a device that a program made has
/// a `linkinfo` with a kind, as the ones of Docker do.
fn own_address(device: &Value, kind: &str) -> Option<String> {
    let is_card = device["link_type"] == "ether" && device["operstate"] == "UP" && device["linkinfo"]["info_kind"].is_null();
    let family = if kind == "-4" { "inet" } else { "inet6" };
    let addresses = device["addr_info"].as_array().filter(|_| is_card)?;
    let own = addresses.iter().find(|one| one["family"] == family && one["scope"] == "global")?;
    own["local"].as_str().map(clean)
}

/// The Wi-Fi network in use.
struct Joined {
    name: String,
    signal: String,
    interface: String,
}

/// `None` without one, and an error when it cannot be read. Nothing looks for
/// networks, which takes seconds.
fn joined(sys: &dyn System) -> Result<Option<Joined>, ()> {
    let fields = ["LC_ALL=C", "nmcli", "-t", "-f", "IN-USE,SIGNAL,DEVICE,SSID", "device", "wifi", "list", "--rescan", "no"];
    let said = read("env", &fields, sys).ok_or(())?;
    let Some(line) = said.lines().find_map(|line| line.strip_prefix("*:")) else {
        return Ok(None);
    };
    let mut parts = line.splitn(3, ':');
    let (Some(signal), Some(interface), Some(name)) = (parts.next(), parts.next(), parts.next()) else {
        return Err(());
    };
    Ok(Some(Joined {
        // It writes `\:` for a colon in a name.
        name: clean(&name.replace("\\:", ":").replace("\\\\", "\\")),
        signal: signal.into(),
        interface: interface.into(),
    }))
}

fn wifi(sys: &dyn System, paths: &Paths) -> Result<String, String> {
    if let Some(Joined { name, signal, .. }) = joined(sys).ok().flatten().filter(|joined| !joined.name.is_empty()) {
        return Ok(format!("You are on the Wi-Fi network {name}, with a signal of {signal}%."));
    }
    // It may be a cable, or nothing.
    on_desktop(Topic::Network, sys, paths).ok_or("Makase could not read the network.".into())
}

/// It goes into the answer as it is, and into nothing else. What went wrong is
/// told in words of our own, so that no part of it can get into an error.
fn wifi_password(sys: &dyn System) -> Result<String, String> {
    let no = || "Makase could not read the Wi-Fi password.".to_string();
    let Some(Joined { name, interface, .. }) = joined(sys).map_err(|()| no())? else {
        return Ok("You are on no Wi-Fi network.".into());
    };
    let Output { ok, stdout, stderr, .. } = sys.ask("omarchy-network-password", &[interface]).map_err(|_| no())?;
    // A space may be part of it.
    let password = stdout.trim_end_matches(['\n', '\r']);
    let network = if name.is_empty() { "this network" } else { &name };
    match stderr.as_str() {
        _ if ok && !password.is_empty() => Ok(format!("The password of {network}: {password}")),
        why if why.contains("has no password") => Ok(format!("{network} has no password.").replacen("this", "This", 1)),
        why if why.contains("Enterprise") => Ok("Everybody has a password of their own on this network, and Omarchy does not show it.".into()),
        why if why.contains("No active") => Ok("You are on no Wi-Fi network.".into()),
        _ => Err(no()),
    }
}

/// The zone is in the answer, so that a city of the same name elsewhere shows.
fn time_in(zone: &str, sys: &dyn System) -> Result<String, String> {
    if !is_zone(zone) {
        return Err("Makase does not know the time there.".into());
    }
    let said = read("env", &[&format!("TZ={zone}"), "date", "+%H:%M on %A, %-d %B %z"], sys).unwrap_or_default();
    let Some((time, offset)) = said.trim().rsplit_once(' ') else {
        return Err("Makase could not read the time there.".into());
    };
    let apart = minutes_of(offset).map(|there| there - clock::ahead(journal::now()) / 60);
    let apart = match apart {
        None => String::new(),
        Some(0) => ", the same time as here".into(),
        Some(apart) => format!(", {} {} here", spoken_minutes(apart.unsigned_abs() as u32), if apart > 0 { "ahead of" } else { "behind" }),
    };
    Ok(format!("It is {time} there{apart}, in the time zone {zone}."))
}

/// "3pm in New York" as the time here, or the other way round. Both are of today.
fn time_as(time: &str, zone: &str, is_there: bool, sys: &dyn System) -> Result<String, String> {
    let at = days::time_of_day(time).ok_or("Makase takes only a time of day for that, such as 3pm.")?;
    if !is_zone(zone) {
        return Err("Makase does not know the time there.".into());
    }
    let said = read("env", &[&format!("TZ={zone}"), "date", "+%H:%M on %A %z"], sys).unwrap_or_default();
    let there = said
        .trim()
        .rsplit_once(' ')
        .and_then(|(_, offset)| minutes_of(offset))
        .ok_or("Makase could not read the time there.")?;
    Ok(time_apart(at, there - clock::ahead(journal::now()) / 60, zone, is_there))
}

/// `at` is in minutes since midnight, and `ahead` how far the clocks there are.
fn time_apart(at: i64, ahead: i64, zone: &str, is_there: bool) -> String {
    const DAY: i64 = 24 * 60;
    let other = if is_there { at - ahead } else { at + ahead };
    let day = match other.div_euclid(DAY) {
        0 => "",
        1.. => " on the next day",
        _ => " on the day before",
    };
    let shown = |minutes: i64| format!("{:02}:{:02}", minutes.rem_euclid(DAY) / 60, minutes.rem_euclid(DAY) % 60);
    let (at, other) = (shown(at), shown(other));
    if is_there {
        format!("When it is {at} in the time zone {zone}, it is {other}{day} here.")
    } else {
        format!("When it is {at} here, it is {other}{day} in the time zone {zone}.")
    }
}

/// The minutes of `+0530`.
fn minutes_of(offset: &str) -> Option<i64> {
    let digits = offset
        .strip_prefix(['+', '-'])
        .filter(|digits| digits.len() == 4 && digits.bytes().all(|byte| byte.is_ascii_digit()))?;
    let minutes = digits[..2].parse::<i64>().ok()? * 60 + digits[2..].parse::<i64>().ok()?;
    Some(if offset.starts_with('-') { -minutes } else { minutes })
}

/// Omarchy keeps the ones on the screen in one file and those of the last day
/// in another. It keeps none that asks for that, so how long ago it was is in
/// the answer. Codes are gone from them already.
fn last_notification(paths: &Paths, now: u64) -> String {
    let all = ["live.json", "history.json"].iter().filter_map(|file| {
        let text = std::fs::read_to_string(paths.omarchy_state.join("notifications").join(file)).ok()?;
        serde_json::from_str::<Vec<Value>>(&text).ok()
    });
    // Omarchy's own tips are among them.
    let others = all.flatten().filter(|one| one["app"] != "omarchy-action" && one["ts"].is_number());
    let when = |one: &Value| one["ts"].as_f64().unwrap_or(0.0);
    let Some(last) = others.max_by(|a, b| when(a).total_cmp(&when(b))) else {
        return "Omarchy kept no notification from the last day.".into();
    };
    let text = |key: &str, most: usize| shortened(&without_tags(last[key].as_str().unwrap_or("")), most);
    let minutes = (now as f64 - when(&last)).max(0.0) as u32 / 60;
    let ago = if minutes == 0 { "just now".into() } else { format!("{} ago", spoken_minutes(minutes)) };
    // For a message in the browser this is the site.
    let from = [text("source", 80), text("app", 80)]
        .into_iter()
        .find(|name| !name.is_empty())
        .unwrap_or("Something".into());
    let (summary, body) = (text("summary", 200), text("body", 600));
    let stop = if summary.is_empty() || body.is_empty() || summary.ends_with(['.', '!', '?', ':']) {
        ""
    } else {
        "."
    };
    match format!("{summary}{stop} {body}").trim() {
        "" => format!("{from}, {ago}, without a word."),
        said => format!("{from}, {ago}: {said}"),
    }
}

/// Without the marks of a web page, which a message may have.
fn without_tags(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        let inside = &rest[at + 1..];
        match inside.find('>').filter(|_| inside.starts_with(|c: char| c == '/' || c.is_ascii_alphabetic())) {
            Some(end) => {
                out.push(' ');
                rest = &inside[end + 1..];
            }
            // "a < b" is no mark.
            None => {
                out.push('<');
                rest = inside;
            }
        }
    }
    out.push_str(rest);
    // `&amp;` comes last, or `&amp;lt;` would become a mark.
    [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#39;", "'"), ("&nbsp;", " "), ("&amp;", "&")]
        .iter()
        .fold(out, |text, (code, mark)| text.replace(code, mark))
}

/// Somebody else's words on one line, without letters that nobody sees and not
/// longer than `most` letters.
fn shortened(text: &str, most: usize) -> String {
    let text = text.split_whitespace().map(clean).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    match text.char_indices().nth(most) {
        Some((end, _)) => format!("{}\u{2026}", text[..end].trim_end()),
        None => text,
    }
}

fn one_spaced(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

// A question changes nothing. The place of the weather is the one thing here that
// somebody can set.

/// What `back` calls the place of the weather.
const PLACE: &str = "weather";

pub fn plan(deed: &Deed, _sys: &dyn System, paths: &Paths) -> Result<Planned, String> {
    let set = here::weather_set(paths);
    match deed.card.id {
        "weather.place" => {
            let name = here::place_named(deed.with.first().ok_or("Which place?")?)?;
            let is_set = set.is_some_and(|set| set["name"].as_str().is_some_and(|now| now.to_lowercase() == name.to_lowercase()));
            Ok(Planned {
                already: is_set.then(|| format!("The weather is for {name} already.")),
                detail: format!("omarchy-weather-location --set {name}"),
                says: vec![name],
                ..Planned::default()
            })
        }
        "weather.here" => Ok(Planned {
            already: set
                .is_none()
                .then(|| "No place is set, so Omarchy takes the one this computer seems to be in already.".into()),
            detail: "omarchy-weather-location --clear".into(),
            ..Planned::default()
        }),
        _ => unknown(deed),
    }
}

pub fn way_back(deed: &Deed, _sys: &dyn System, paths: &Paths) -> Result<Back, String> {
    Ok(match deed.card.id {
        "weather.place" | "weather.here" => Back::Deed {
            owner: crate::cards::Owner::Fact.name().into(),
            what: PLACE.into(),
            on: None,
            was: here::weather_set(paths).unwrap_or(Value::Null),
        },
        _ => Back::None,
    })
}

pub fn run(deed: &Deed, sys: &dyn System, _paths: &Paths) -> Result<Done, String> {
    match deed.card.id {
        "weather.place" => {
            let name = here::place_named(deed.with.first().ok_or("Which place?")?)?;
            set_place(vec!["--set".into(), name], sys)?;
        }
        "weather.here" => set_place(vec!["--clear".into()], sys)?,
        _ => return unknown(deed),
    }
    Ok(Done::default())
}

fn set_place(args: Vec<String>, sys: &dyn System) -> Result<(), String> {
    let out = sys.run("omarchy-weather-location", &args).map_err(|_| "This Omarchy has no place for the weather.")?;
    out.ok.then_some(()).ok_or_else(|| "Omarchy did not take that place for the weather.".into())
}

pub fn knows(what: &str) -> bool {
    what == PLACE
}

pub fn back(what: &str, _on: Option<&WindowId>, was: &Value, sys: &dyn System, _paths: &Paths) -> Result<(), String> {
    if what != PLACE {
        return Err("a question changes nothing that could go back".into());
    }
    let args = if was.is_null() { Some(vec!["--clear".into()]) } else { here::place_args(was) };
    set_place(args.ok_or("The place the weather was for is not known.")?, sys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{self, tests::Kit};
    use crate::reader;

    const NMCLI: &str = "env LC_ALL=C nmcli -t -f IN-USE,SIGNAL,DEVICE,SSID device wifi list --rescan no";
    const PASSWORD: &str = "  hunter2 & \"co\" ";

    fn told(kit: &Kit, id: &str, with: &[&str]) -> Result<Told, String> {
        let (card, with) = (cards::find(id).unwrap(), words(with));
        tell(&Deed { card, with: &with, on: None }, &kit.sys, &kit.paths)
    }

    fn text(kit: &Kit, id: &str) -> String {
        told(kit, id, &[]).map_or_else(|why| format!("error: {why}"), |told| told.text)
    }

    /// The card and its value that a request is for.
    fn card_of(request: &str) -> String {
        match reader::read(request, &Kit::new().here()) {
            Read::One(reading) => match &reading.values[..] {
                [] => reading.card.unwrap().id.into(),
                values => format!("{}={}", reading.card.unwrap().id, values[0].id),
            },
            Read::Which(readings) => format!("{} of them", readings.len()),
            Read::Needs(open) => format!("{}?", open.card.id),
            Read::No => "no".into(),
            Read::Out(why) => why,
        }
    }

    fn notes(paths: &Paths, file: &str, text: &str) {
        let folder = paths.omarchy_state.join("notifications");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(file), text).unwrap();
    }

    #[test]
    fn questions_lead_to_their_cards() {
        for (request, wanted) in [
            ("what's the weather like", "ask.weather"),
            ("What's the weather today?", "ask.weather"),
            ("how cold is it outside", "ask.weather"),
            ("how much disk space is left?", "ask.disk"),
            ("is my drive full", "ask.disk"),
            ("do i have enough disk space", "ask.disk"),
            ("how much ram do i have", "ask.memory"),
            ("how much memory is free", "ask.memory"),
            ("how much ram is being used", "ask.memory"),
            ("what graphics card do i have", "ask.graphics"),
            ("what's my ip address", "ask.address"),
            ("what wifi am i on", "ask.wifi"),
            ("wifi name", "ask.wifi"),
            ("which network am I connected to?", "ask.wifi"),
            ("what's the wi-fi password", "ask.wifi_password"),
            ("i forgot the wifi password", "ask.wifi_password"),
            ("what's the security key of the wifi", "ask.wifi_password"),
            ("tell me what that popup said", "ask.notification"),
            ("what time is it in tokyo", "ask.city=Asia/Tokyo"),
            ("What time is it in New York right now?", "ask.city=America/New_York"),
            ("what's the time in S\u{e3}o Paulo", "ask.city=America/Sao_Paulo"),
            ("time in port-au-prince", "ask.city=America/Port-au-Prince"),
            ("what time is it in osaka", "ask.city=Asia/Tokyo"),
            ("tokyo time", "ask.city=Asia/Tokyo"),
            ("what time is it in easter island", "ask.city=Pacific/Easter"),
            ("what time is it in birmingham", "2 of them"),
            ("what time is it in another city", "ask.city?"),
            ("what is 15% of 80", "ask.sum=15% of 80"),
            ("split 86 by 4", "ask.sum=split 86 by 4"),
            ("how many km is 5 miles", "ask.sum=km is 5 miles"),
            ("20 c in fahrenheit", "ask.sum=20 c in fahrenheit"),
            ("how many days until march 31", "ask.day=march 31"),
            ("how long till noon?", "ask.day=noon"),
            ("what time will it be in 3 hours", "ask.day=in 3 hours"),
            ("is tomorrow a saturday", "ask.day=tomorrow"),
            ("how hot is this thing running", "ask.heat"),
            ("how long has this computer been on", "ask.uptime"),
            ("which output is the sound going through", "ask.output"),
            ("is the clicker connected", "ask.devices"),
            ("any updates waiting?", "ask.updates"),
            ("what timezone am i in", "ask.zone"),
            ("how many hours ahead is tokyo", "ask.city=Asia/Tokyo"),
            ("what time is it in london and tokyo", "ask.city=Europe/London,Asia/Tokyo"),
            ("what time is it in tokyo and here", "ask.city=Asia/Tokyo"),
            ("can i call my mum in manila now", "ask.city=Asia/Manila"),
            ("is it too early to phone dubai", "ask.city=Asia/Dubai"),
            ("is it raining outside right now", "ask.weather"),
            ("if i leave in 25 minutes what time is it then", "ask.day=in 25 minutes"),
            ("how many days between today and august 1", "ask.day=august 1"),
            ("what day was november 20", "ask.day=was november 20"),
            ("was november 20 a friday", "ask.day=was november 20"),
            ("what date was 3 weeks ago", "ask.day=was 3 weeks ago"),
            ("whats 5'10 in cm", "ask.sum=5'10 in cm"),
            ("how many days are left this year", "ask.day=many days are left this year"),
            ("whats 5pm in new york here", "ask.time_here=5pm"),
            ("if its 3pm in tokyo what time is it here", "ask.time_here=3pm"),
            ("when its noon here what time is it in london", "ask.time_there=noon"),
        ] {
            assert_eq!(card_of(request), wanted, "{request}");
            // What is asked before the cards leaves it to them.
            assert_eq!(crate::by_words(request, &Kit::new().here()), Ok(None), "{request}");
        }
    }

    /// `notices.rs` is asked first, and shows the last ones on the screen.
    #[test]
    fn the_last_notification_is_told_where_notices_lets_it_pass() {
        for request in [
            "tell me the last notification",
            "give me my last popup",
            "what does the last notification say",
            "tell me what that alert said",
        ] {
            assert_eq!((card_of(request).as_str(), crate::notices::whole(request)), ("ask.notification", None), "{request}");
        }
    }

    /// A word more is another question, and one for nobody here.
    #[test]
    fn a_question_with_a_word_left_has_no_card() {
        for request in [
            "what's the weather on mars",
            "weather on mars",
            "what's the weather in paris",
            "what's the weather tomorrow",
            "will it rain",
            "show the weather in the bar",
            "what time is it",
            "what's the time",
            "what time is it in the bar",
            "what time is it on mars",
            "what's the time in 24 hour format",
            "what is my public ip",
            "what's my password",
            "what is the key for the wifi",
            "what's the key to the wifi",
            "what's the key for the network",
            "what's the wifi key",
            "wake time",
            "center time",
            "change the wifi password",
            "what's the wifi password of my neighbor",
            "how much disk space does firefox use",
            "how much memory does firefox use",
            "how hot is it",
            "turn off the last notification",
        ] {
            assert_eq!(card_of(request), "no", "{request}");
        }
    }

    #[test]
    fn every_zone_of_the_list_is_on_the_disk() {
        for line in CITIES.lines().filter(|line| !line.starts_with('#')) {
            let (name, zone) = line.split_once('\t').unwrap();
            assert!(is_zone(zone), "{line}");
            assert!(!matches!(city(&name.split(' ').collect::<Vec<_>>()), Took::No), "{line}");
        }
        for name in SAMPLES {
            assert!(matches!(city(&name.split(' ').collect::<Vec<_>>()), Took::Yes(_)), "{name}");
        }
        for zone in ["", "Nowhere", "Asia/Nowhere", "../../etc/passwd", "/etc/passwd", "Asia/", "Asia", "Asia/Tokyo x"] {
            assert!(!is_zone(zone), "{zone}");
        }
    }

    #[test]
    fn a_time_names_its_zone() {
        let kit = Kit::new();
        kit.sys.reply("env TZ=Asia/Tokyo date +%H:%M on %A, %-d %B %z", "11:01 on Friday, 1 January +0900\n");
        // How far apart they are depends on where this runs.
        let text = told(&kit, "ask.city", &["Asia/Tokyo"]).unwrap().text;
        assert!(
            text.starts_with("It is 11:01 on Friday, 1 January there, ") && text.ends_with("here, in the time zone Asia/Tokyo."),
            "{text}"
        );
        assert_eq!((minutes_of("+0530"), minutes_of("-0330"), minutes_of("")), (Some(330), Some(-210), None));
        assert_eq!(
            (from_utc(3600), from_utc(-12_600), from_utc(0)),
            ("1 hour ahead of UTC".into(), "3 hours 30 minutes behind UTC".into(), "the same as UTC".into())
        );
        assert_eq!(time_apart(17 * 60, -360, "X/Y", true), "When it is 17:00 in the time zone X/Y, it is 23:00 here.");
        assert_eq!(
            time_apart(60, 540, "X/Y", true),
            "When it is 01:00 in the time zone X/Y, it is 16:00 on the day before here."
        );
        assert_eq!(
            time_apart(17 * 60, 540, "X/Y", false),
            "When it is 17:00 here, it is 02:00 on the next day in the time zone X/Y."
        );
        // `date` would say what time it is in UTC.
        assert!(told(&kit, "ask.city", &["Asia/Nowhere"]).is_err());
        assert!(!kit.sys.calls.borrow().iter().any(|call| call.contains("Nowhere")));
    }

    #[test]
    fn the_weather_says_who_told() {
        let kit = Kit::new();
        kit.sys
            .reply("omarchy-weather-status", "Dulles Town Center  \u{b7}  Temp 34\u{b0}F  \u{b7}  Wind \u{2198}2mph\n");
        let wanted = "Now: Dulles Town Center \u{b7} Temp 34\u{b0}F \u{b7} Wind \u{2198}2mph, from wttr.in.";
        assert_eq!(
            told(&kit, "ask.weather", &[]),
            Ok(Told {
                text: wanted.into(),
                secret: false
            })
        );
        kit.sys.fail("omarchy-weather-status", "");
        assert_eq!(text(&kit, "ask.weather"), "Omarchy got no weather. Is this computer online?");
        kit.sys.missing("omarchy-weather-status");
        assert_eq!(text(&kit, "ask.weather"), "error: Makase could not ask Omarchy for the weather.");
    }

    #[test]
    fn the_disk_and_the_memory_are_counted() {
        let kit = Kit::new();
        let df = format!("df -B1 --output=avail,size,pcent / {}", kit.paths.home.display());
        let disks = |rows: &str| {
            kit.sys.reply(&df, &format!("Avail 1B-blocks Use%\n{rows}"));
            text(&kit, "ask.disk")
        };
        assert_eq!(
            disks("35433480192 40802189312 13%\n35433480192 40802189312 13%\n"),
            "35 GB of 41 GB on the disk is free. It is 13% full."
        );
        assert_eq!(
            disks("5433480192 40802189312 87%\n1500000000000 2000000000000 25%\n"),
            "5.4 GB of 41 GB is free for the system, and 1.5 TB of 2 TB for your home folder."
        );
        assert!(disks("").starts_with("error: "));

        // In German, where the line with the numbers starts with another word.
        kit.sys.reply(
            "free -b",
            "       gesamt  benutzt\nSpeicher: 6198468608 1400000000 2100000000 30000000 2700000000 4004855808\nSwap: 0 0 0\n",
        );
        assert_eq!(text(&kit, "ask.memory"), "3.7 GB of 5.8 GB of memory is free. 35% is in use.");
        kit.sys.missing("free");
        assert!(text(&kit, "ask.memory").starts_with("error: "));
    }

    #[test]
    fn the_sensors_say_how_hot_it_is() {
        let kit = Kit::new();
        let sensor = |n: u32, name: &str, heat: &str| format!("/sys/class/hwmon/hwmon{n}/name:{name}\n/sys/class/hwmon/hwmon{n}/temp1_input:{heat}\n");
        let asks = "grep -s -H  ".to_string()
            + &(0..SENSORS)
                .map(|n| format!("/sys/class/hwmon/hwmon{n}/name /sys/class/hwmon/hwmon{n}/temp1_input"))
                .collect::<Vec<_>>()
                .join(" ");
        let heat = |said: &str| {
            kit.sys.reply(&asks, said);
            text(&kit, "ask.heat")
        };
        let board = sensor(0, "acpitz", "47000");
        assert_eq!(heat(&board), "The inside of this computer is at 47 \u{b0}C, which is 117 \u{b0}F.");
        let both = board + &sensor(1, "amdgpu", "41000") + &sensor(12, "k10temp", "54625");
        assert_eq!(heat(&both), "The processor is at 55 \u{b0}C, which is 130 \u{b0}F. The graphics chip is at 41 \u{b0}C.");
        assert!(heat(&sensor(2, "coretemp", "97000")).ends_with(" That is hot."));
        assert!(heat(&sensor(33, "coretemp", "54000")).starts_with("The processor is at 54"));
        assert_eq!(heat(&sensor(2, "nvme", "38000")), "This computer has no sensor that says how hot it is.");
    }

    #[test]
    fn the_computer_has_the_name_its_maker_gave_it() {
        const ASKS: &str = "grep -a -s -H  /sys/class/dmi/id/sys_vendor /sys/class/dmi/id/product_name /sys/class/dmi/id/product_version /proc/device-tree/model";
        const DMI: &str = "/sys/class/dmi/id";
        let of = |said: &str| {
            let kit = Kit::new();
            kit.sys.reply(ASKS, said);
            text(&kit, "ask.model")
        };
        let lenovo = format!("{DMI}/sys_vendor:LENOVO\n{DMI}/product_name:21CBCTO1WW\n{DMI}/product_version:ThinkPad X1 Carbon Gen 10\n");
        assert_eq!(of(&lenovo), "This computer is a ThinkPad X1 Carbon Gen 10 from LENOVO.");
        let board = format!("{DMI}/sys_vendor:ASUS\n{DMI}/product_name:System Product Name\n{DMI}/product_version:System Version\n");
        assert_eq!(of(&board), "This computer is from ASUS. It does not say which model.");
        assert_eq!(of("/proc/device-tree/model:Apple MacBook Air (M2)\u{0}\n"), "This computer is an Apple MacBook Air (M2).");
        assert_eq!(of(""), "This computer does not say which model it is.");
    }

    #[test]
    fn the_computer_is_described() {
        let kit = Kit::new();
        kit.sys.reply("cat /proc/uptime", "19620.15 70000.00\n");
        assert!(text(&kit, "ask.uptime").starts_with("This computer has been on for 5 hours 27 minutes, since "));
        kit.sys.reply("cat /proc/uptime", "432000.15 1\n");
        assert!(text(&kit, "ask.uptime").starts_with("This computer has been on for 5 days, since "));
        let lscpu = "CPU(s):  12\n  On-line CPU(s) list: 0-11\nModel name:  Intel(R) Core(TM) i7\nCore(s) per socket:  10\nSocket(s):  1\n";
        kit.sys.reply("env LC_ALL=C lscpu", lscpu);
        assert_eq!(text(&kit, "ask.processor"), "The processor is Intel(R) Core(TM) i7. It has 10 cores and 12 threads.");
        kit.sys.reply("env LC_ALL=C lscpu", "CPU(s): 8\nModel name: -\nCore(s) per socket: -\n");
        assert_eq!(text(&kit, "ask.processor"), "The processor has 8 cores.");
        kit.sys.reply("uname -n", "desk\n").reply("id -un", "sam\n").reply("uname -r", "6.18.2-arch1-1\n");
        assert_eq!(text(&kit, "ask.name"), "This computer is called desk, and you are signed in as sam.");
        assert_eq!(text(&kit, "ask.kernel"), "The kernel is Linux 6.18.2-arch1-1.");
        assert!(text(&kit, "ask.zone").starts_with("error: "));
    }

    #[test]
    fn what_the_sound_goes_through_is_named() {
        let kit = Kit::new();
        kit.sys.reply("pactl get-default-sink", "card\n").reply(
            "env LC_ALL=C pactl -f json list sinks",
            r#"[{"name":"hdmi","description":"TV","ports":[]},{"name":"card","description":"Built-in Audio","active_port":"b","ports":[{"name":"a","description":"Speaker"},{"name":"b","description":"Headphones"}]}]"#,
        );
        assert_eq!(text(&kit, "ask.output"), "The sound comes out of Built-in Audio, Headphones.");
        assert!(text(&kit, "ask.input").starts_with("error: "));
        let sources = "env LC_ALL=C pactl -f json list sources";
        kit.sys
            .reply("pactl get-default-source", "mic\n")
            .reply(sources, r#"[{"name":"mic","description":"Webcam","ports":[]}]"#);
        assert_eq!(text(&kit, "ask.input"), "The microphone in use is Webcam.");
        // The sound server names one that is not in its list.
        for (all, says) in [
            (
                r#"[{"name":"card.monitor","description":"Monitor of Built-in Audio","ports":[]}]"#,
                "No microphone is connected.",
            ),
            ("[]", "No microphone is connected."),
            (r#"[{"name":"other","description":"Other","ports":[]}]"#, "error: "),
        ] {
            kit.sys.reply(sources, all);
            assert!(text(&kit, "ask.input").starts_with(says), "{all}");
        }
        kit.sys.reply(sources, r#"[{"name":"mic","description":"Monitor of TV","ports":[]}]"#);
        assert_eq!(text(&kit, "ask.input"), "No microphone is connected.");
    }

    #[test]
    fn what_is_connected_over_bluetooth_is_named() {
        let kit = Kit::new();
        kit.sys.reply(
            "bluetoothctl devices Connected",
            "Device 00:11:22:33:44:55 Sony\u{202e} XM4\nDevice AA:BB:CC:DD:EE:FF Mouse\n",
        );
        kit.sys.reply("bluetoothctl info 00:11:22:33:44:55", "\tName: Sony XM4\n\tBattery Percentage: 0x50 (80)\n");
        assert_eq!(
            text(&kit, "ask.devices"),
            "Connected over Bluetooth: Sony XM4 with 80% battery, Mouse. Makase cannot tell what is on a cable."
        );
        kit.sys.reply("bluetoothctl devices Connected", "");
        assert!(text(&kit, "ask.devices").starts_with("Nothing is connected over Bluetooth."));
        kit.sys.no_bluetooth.set(true);
        assert!(text(&kit, "ask.devices").starts_with("This computer has no Bluetooth."));
    }

    #[test]
    fn omarchy_looks_for_updates() {
        let kit = Kit::new();
        let check = "omarchy-update-available";
        kit.sys.reply(check, "omarchy 4.6.2-1 -> 4.6.3-1\n");
        assert_eq!(
            text(&kit, "ask.updates"),
            "An update is ready: omarchy 4.6.2-1 -> 4.6.3-1. To install it, type: update omarchy"
        );
        kit.sys.reply(check, "Omarchy is up to date\n");
        assert_eq!(text(&kit, "ask.updates"), "Omarchy is up to date.");
        kit.sys.fail(check, "Could not check for Omarchy updates\n");
        assert_eq!(text(&kit, "ask.updates"), "Omarchy could not look for updates. Is this computer online?");
    }

    #[test]
    fn graphics_chips_are_named() {
        let kit = Kit::new();
        let lspci = |lines: &str| {
            kit.sys.reply("lspci", lines);
            text(&kit, "ask.graphics")
        };
        let intel = "00:00.0 Host bridge: Intel Corporation Device 4621\n00:02.0 VGA compatible controller: Intel Corporation UHD Graphics (rev 07)\n";
        assert_eq!(lspci(intel), "The graphics chip is Intel Corporation UHD Graphics.");
        assert_eq!(
            lspci(&format!("{intel}01:00.0 3D controller: NVIDIA Corporation AD107M [GeForce RTX 4060] (rev a1)\n")),
            "This computer has 2 graphics chips: Intel Corporation UHD Graphics and NVIDIA Corporation AD107M [GeForce RTX 4060]."
        );
        assert_eq!(lspci(""), "Makase found no graphics chip with a name.");
    }

    #[test]
    fn the_address_is_the_one_on_this_network() {
        let kit = Kit::new();
        let (four, six) = ("ip -4 -j route get 1.1.1.1", "ip -6 -j route get 2606:4700:4700::1111");
        kit.sys.fail(four, "Network is unreachable").fail(six, "Network is unreachable");
        assert_eq!(text(&kit, "ask.address"), "This computer has no address, because it is on no network.");
        kit.sys.reply(six, r#"[{"prefsrc":"2001:db8::7"}]"#);
        assert_eq!(text(&kit, "ask.address"), "This computer is 2001:db8::7 on its network.");
        kit.sys.reply(four, r#"[{"dst":"1.1.1.1","dev":"enp0s4","prefsrc":"10.0.2.15","uid":1000}]"#);
        assert_eq!(text(&kit, "ask.address"), "This computer is 10.0.2.15 on its network.");
    }

    /// The route goes through the VPN, and only the card's address is of use at home.
    #[test]
    fn a_vpn_does_not_hide_the_address_at_home() {
        let kit = Kit::new();
        kit.sys.reply("ip -4 -j route get 1.1.1.1", r#"[{"dst":"1.1.1.1","dev":"wg0","prefsrc":"10.2.0.2"}]"#);
        let lo = r#"{"ifname":"lo","link_type":"loopback","operstate":"UNKNOWN","addr_info":[{"family":"inet","local":"127.0.0.1","scope":"host"}]}"#;
        let docker =
            r#"{"ifname":"docker0","link_type":"ether","operstate":"UP","linkinfo":{"info_kind":"bridge"},"addr_info":[{"family":"inet","local":"172.17.0.1","scope":"global"}]}"#;
        let card = r#"{"ifname":"wlan0","link_type":"ether","operstate":"UP","addr_info":[{"family":"inet6","local":"2001:db8::7","scope":"global"},{"family":"inet","local":"192.168.1.23","scope":"global"}]}"#;
        let wg =
            r#"{"ifname":"wg0","link_type":"none","operstate":"UNKNOWN","linkinfo":{"info_kind":"wireguard"},"addr_info":[{"family":"inet","local":"10.2.0.2","scope":"global"}]}"#;
        kit.sys.reply("ip -d -j address", &format!("[{lo},{docker},{card},{wg}]"));
        assert_eq!(
            text(&kit, "ask.address"),
            "This computer is 192.168.1.23 on its network. A VPN is on, and there it is 10.2.0.2."
        );
        kit.sys.reply("ip -d -j address", &format!("[{lo},{docker},{wg}]"));
        assert_eq!(text(&kit, "ask.address"), "This computer is 10.2.0.2 on the connection wg0.");
        // A bridge that the computer is on the network with is no VPN.
        kit.sys.reply("ip -4 -j route get 1.1.1.1", r#"[{"dst":"1.1.1.1","dev":"docker0","prefsrc":"172.17.0.1"}]"#);
        assert_eq!(text(&kit, "ask.address"), "This computer is 172.17.0.1 on its network.");
    }

    #[test]
    fn the_network_is_named() {
        let kit = Kit::new();
        kit.sys.reply(NMCLI, " :40:wlan0:Cafe\n*:70:wlan0:Home\\: up\u{202e}stairs\n");
        assert_eq!(text(&kit, "ask.wifi"), "You are on the Wi-Fi network Home: upstairs, with a signal of 70%.");
        kit.sys.reply(NMCLI, " :40:wlan0:Cafe\n").reply("omarchy network status", "ethernet\tenp0s4\t\t\n");
        assert_eq!(text(&kit, "ask.wifi"), "You are connected by cable.");
        kit.sys.fail("omarchy network status", "");
        assert!(text(&kit, "ask.wifi").starts_with("error: "));
    }

    #[test]
    fn a_password_is_shown_as_it_is() {
        let kit = Kit::new();
        let ask = "omarchy-network-password wlan0";
        kit.sys.fail(NMCLI, "Error: NetworkManager is not running.\n");
        assert_eq!(text(&kit, "ask.wifi_password"), "error: Makase could not read the Wi-Fi password.");
        kit.sys.reply(NMCLI, " :40:wlan0:Cafe\n");
        assert_eq!(text(&kit, "ask.wifi_password"), "You are on no Wi-Fi network.");
        kit.sys.reply(NMCLI, "*:70:wlan0:Home\n").reply(ask, &format!("{PASSWORD}\n"));
        let wanted = Told {
            text: format!("The password of Home: {PASSWORD}"),
            secret: true,
        };
        assert_eq!(told(&kit, "ask.wifi_password", &[]), Ok(wanted));
        for (why, wanted) in [
            ("This network has no password\n", "Home has no password."),
            ("No active Wi-Fi connection\n", "You are on no Wi-Fi network."),
            ("Could not read the Wi-Fi password\n", "error: Makase could not read the Wi-Fi password."),
            ("psk=hunter2\n", "error: Makase could not read the Wi-Fi password."),
        ] {
            kit.sys.fail(ask, why);
            assert_eq!(text(&kit, "ask.wifi_password"), wanted);
        }
        assert!({
            kit.sys.fail(ask, "Enterprise Wi-Fi has no shareable password\n");
            text(&kit, "ask.wifi_password").starts_with("Everybody has")
        });
    }

    #[test]
    fn the_newest_notification_is_told() {
        let kit = Kit::new();
        let last = || last_notification(&kit.paths, 10_000);
        assert_eq!(last(), "Omarchy kept no notification from the last day.");
        notes(&kit.paths, "live.json", "");
        notes(&kit.paths, "history.json", r#"[{"app":"omarchy-action","summary":"A tip","ts":9999.5}]"#);
        assert_eq!(last(), "Omarchy kept no notification from the last day.");
        notes(
            &kit.paths,
            "history.json",
            r#"[{"app":"Mail","summary":"Hello","body":"","ts":9100.1},{"app":"Old","summary":"Before","ts":5}]"#,
        );
        assert_eq!(last(), "Mail, 14 minutes ago: Hello");
        notes(
            &kit.paths,
            "live.json",
            r#"[{"app":"Chromium","source":"chat.example.org","summary":"Ann","body":"<b>Lunch</b> &amp; tea?\nAt\u202e 1 &lt; 2","ts":9990.5},{"app":"omarchy-action","summary":"A tip","ts":9999}]"#,
        );
        assert_eq!(last(), "chat.example.org, just now: Ann. Lunch & tea? At 1 < 2");
        notes(
            &kit.paths,
            "live.json",
            &format!(r#"[{{"app":"","summary":"","body":"{}","ts":99999}}]"#, "word ".repeat(400)),
        );
        assert!(last().starts_with("Something, just now: word word") && last().ends_with("word\u{2026}") && last().chars().count() < 640);
        assert_eq!(without_tags("a < b and <i>c</i> &amp;lt;"), "a < b and  c  &lt;");
    }

    /// While it is typed the box gets a line that says so, and nothing is asked.
    #[test]
    fn what_is_private_or_slow_waits_for_enter() {
        let kit = Kit::new();
        for request in ["what's the wifi password", "what's the weather", "what was that notification"] {
            let event = on_enter(&reader::read(request, &kit.here())).unwrap();
            assert!(event["text"].as_str().unwrap().starts_with("Press Enter to ") && event["on_enter"].is_string(), "{event}");
        }
        assert!(kit.sys.calls.borrow().is_empty());
        assert_eq!(on_enter(&reader::read("how much disk space is left", &kit.here())), None);
        for (id, ..) in ON_ENTER {
            assert!(cards::find(id).is_some(), "{id}");
        }
    }
}
