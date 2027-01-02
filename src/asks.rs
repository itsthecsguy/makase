//! Questions in words that no card has, put into words that one has: "I got 3 boxes
//! at 6.95 each, what does that come to" is "what is 3 * 6.95".
//!
//! Nothing here answers. Each way goes to the cards, and only an answer of theirs
//! counts. A way is made only if the whole question fits, so a word that is not
//! understood keeps it a question without an answer.

use crate::clock;
use crate::facts;
use crate::request::{length_of, spoken_minutes};
use crate::slot::{number_word, Took};
use crate::state;
use crate::units;

/// The longest question that is looked at, in letters.
const LONGEST: usize = 200;

const MONEY: &str = "euro euros eur dollar dollars usd buck bucks quid gbp chf francs";
/// What opens a question.
const OPENS: &[&str] = &["what", "which", "where", "when", "how", "is", "are", "am", "do", "does", "did"];

fn is_in(list: &str, word: &str) -> bool {
    list.split_whitespace().any(|one| one == word)
}

fn is_number(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_digit()) && word.parse::<f64>().is_ok()
}

/// The words in small letters. A mark that ends a part is a word of its own, ",".
fn words_of(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in text.to_lowercase().replace('\u{2019}', "'").split_whitespace() {
        let bare = word.trim_matches(|c: char| ",.!?;:\"()".contains(c));
        let long = match bare {
            "what's" | "whats" | "wats" => "what is",
            "where's" | "wheres" => "where is",
            "how's" | "hows" => "how is",
            "when's" | "whens" => "when is",
            "it's" | "its" => "it is",
            "there's" | "theres" => "there is",
            "i've" | "ive" => "i have",
            "i'm" | "im" => "i am",
            "ppl" => "people",
            "w" => "with",
            bare => bare,
        };
        out.extend(long.split(' ').filter(|word| !word.is_empty()).map(String::from));
        if word.ends_with([',', '.', '!', '?', ';', ':']) && !out.last().is_none_or(|last| last == ",") {
            out.push(",".into());
        }
    }
    if out.last().is_some_and(|last| last == ",") {
        out.pop();
    }
    out
}

/// The sum or the time that a little story asks for. This is asked before the cards,
/// because the numbers in it look like the minutes of a timer.
pub fn counted(request: &str) -> Option<String> {
    let has_number = request.contains(|c: char| c.is_ascii_digit()) || request.to_lowercase().split(' ').any(|word| number_word(word).is_some());
    if request.len() > LONGEST || !has_number || request.starts_with('/') {
        return None;
    }
    let words = words_of(request);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let ends = || {
        ends_at(&words).map(|(minutes, from)| match from.as_str() {
            "" => format!("what time is it in {}", spoken_minutes(minutes)),
            from => format!("what time is {} after {from}", spoken_minutes(minutes)),
        })
    };
    let sums: Vec<String> = words
        .iter()
        .enumerate()
        .filter_map(|(at, word)| amount(word, at.checked_sub(1).map(|at| words[at])))
        .collect();
    let words: Vec<&str> = sums.iter().map(String::as_str).filter(|word| *word != "about").collect();
    ends().or_else(|| leaps(&words)).or_else(|| sum_of(&words).map(|sum| format!("what is {sum}")))
}

/// "1249 plus VAT at 20%" and "80 with 19 percent tax" as "1249 + 20%".
fn with_tax(words: &[&str]) -> Option<String> {
    let words = words.strip_prefix(&["what", "is"]).or_else(|| words.strip_prefix(&["how", "much", "is"])).unwrap_or(words);
    let (number, rest) = words.split_first().filter(|(number, _)| is_number(number))?;
    let rest = rest
        .strip_prefix(&["plus"])
        .or_else(|| rest.strip_prefix(&["with"]))
        .or_else(|| rest.strip_prefix(&["and"]))?;
    let is_tax = |word: &&&str| is_in("vat tax tip sales service moms", word);
    let (share, at) = (0..rest.len()).find_map(|at| Some((share(&rest[at..])?, at)))?;
    let more: Vec<&&str> = rest[..at].iter().chain(&rest[at + share.1..]).collect();
    let is_plain = more.iter().any(is_tax) && more.iter().all(|word| is_in("vat tax tip sales service moms at of the a", word));
    is_plain.then(|| format!("{number} + {}", share.0))
}

/// "What do I get if I split 84 by 6" as "84 / 6".
fn done_with(words: &[&str]) -> Option<String> {
    let at = (1..words.len()).find(|at| words[*at] == "i" && is_in("if when", words[at - 1]))?;
    let is_asked = words[..at].starts_with(&["what", "do", "i"]) || words[..at].starts_with(&["what", "is", "it"]) || words[..at].starts_with(&["what", "happens"]);
    let sum = match words[at + 1..] {
        ["split" | "divide", one, "by" | "into" | "between" | "among", two, ..] => [one, "/", two],
        ["multiply" | "times", one, "by" | "with" | "and", two] => [one, "*", two],
        ["add", one, "to" | "and" | "plus", two] => [one, "+", two],
        ["take" | "subtract", one, "from", two] => [two, "-", one],
        _ => return None,
    };
    (is_asked && is_number(sum[0]) && is_number(sum[2])).then(|| sum.join(" "))
}

/// A number without its currency. "20 percent" and "20%" stay two words.
fn amount(word: &str, before: Option<&str>) -> Option<String> {
    let bare = word.trim_matches(['$', '\u{20ac}', '\u{a3}']);
    if is_in(MONEY, bare) && before.is_some_and(|before| is_number(before.trim_matches(['$', '\u{20ac}', '\u{a3}']))) {
        return None;
    }
    if let Some(part) = bare.strip_suffix('%').filter(|part| is_number(part)) {
        return Some(format!("{part}%"));
    }
    // "1,250" has a mark for the thousands.
    let whole = bare.replace(',', "");
    if bare.contains(',') && is_number(&whole) && bare.split(',').skip(1).all(|part| part.split('.').next().is_some_and(|digits| digits.len() == 3)) {
        return Some(whole);
    }
    let bare = if is_number(bare) { bare } else { word };
    Some(number_word(bare).filter(|_| bare != "second").unwrap_or(bare).to_string())
}

/// A share such as "19 percent" at the start, and how many words it takes.
fn share(words: &[&str]) -> Option<(String, usize)> {
    match words {
        [joined, ..] if joined.ends_with('%') => Some((joined.to_string(), 1)),
        [number, "percent", ..] if is_number(number) => Some((format!("{number}%"), 2)),
        _ => None,
    }
}

/// What asks for the result, in front of a story or behind it.
const TOTAL: &[&str] = &[
    "what does that come to",
    "what does it come to",
    "what does that make",
    "what does it cost",
    "how much does that make",
    "how much does that come to",
    "how much does it cost",
    "how much is that",
    "how much is it",
    "how much do i pay",
    "how much do i have to pay",
    "how much do i owe",
    "how much will i pay",
    "how much for all",
    "how much in total",
    "how much altogether",
    "how much",
    "what do i pay",
    "what do i owe",
    "what is that",
    "what is that in total",
    "what is the total",
    "what is the price",
    "what is the new price",
    "what is it then",
    "what is the sum",
    "in total",
    "altogether",
    "total",
];
const LEFT: &[&str] = &[
    "what do i have left",
    "what have i got left",
    "what is left",
    "what is left over",
    "what remains",
    "what is left for me",
    "how much do i have left",
    "how much have i got left",
    "how much is left",
    "how much is left over",
    "how much money is left",
    "how much remains",
    "how much do i get back",
    "what do i get back",
    "how much change do i get",
    "how much left",
];

/// The story without its question. `None` if it has none of these.
fn told<'a, 'b>(words: &'a [&'b str], asks: &[&'static str]) -> Option<&'a [&'b str]> {
    let trim = |words: &'a [&'b str]| {
        let words = words.strip_suffix(&[","]).unwrap_or(words);
        words.strip_suffix(&["then"]).unwrap_or(words)
    };
    asks.iter().find_map(|ask| {
        let ask: Vec<&str> = ask.split(' ').collect();
        let words = trim(words);
        let behind = words.strip_suffix(&ask[..]).map(trim);
        let behind = behind.map(|words| words.strip_suffix(&["so"]).or_else(|| words.strip_suffix(&["and"])).unwrap_or(words));
        let before = || {
            let rest = words.strip_prefix(&ask[..])?;
            let rest = rest.strip_prefix(&[","]).unwrap_or(rest);
            rest.strip_prefix(&["if"]).or_else(|| rest.strip_prefix(&["for"])).or_else(|| rest.strip_prefix(&["when"]))
        };
        behind.or_else(before).filter(|words| !words.is_empty())
    })
}

fn sum_of(words: &[&str]) -> Option<String> {
    if let Some(story) = told(words, LEFT) {
        return rest_of(story);
    }
    let asked = told(words, TOTAL);
    let story = asked.unwrap_or(words);
    items(story, asked.is_some())
        .or_else(|| cheaper(story, asked.is_some()))
        .or_else(|| between(story))
        .or_else(|| added(words))
        .or_else(|| done_with(words))
        .or_else(|| with_tax(words))
        .or_else(|| for_each(words))
        .or_else(|| turned_round(words))
        .or_else(|| checked(words))
        .or_else(|| grown(words))
        .or_else(|| each_hour(words))
}

/// "Add up 12, 30 and 45" and "the sum of 4, 5 and 6".
fn added(words: &[&str]) -> Option<String> {
    const ADDS: &[&[&str]] = &[
        &["add", "up"],
        &["add"],
        &["add", "together"],
        &["sum"],
        &["sum", "of"],
        &["sum", "up"],
        &["the", "sum", "of"],
        &["total", "of"],
        &["the", "total", "of"],
    ];
    let words = words.strip_prefix(&["what", "is"]).unwrap_or(words);
    let words = words.strip_suffix(&["together"]).or_else(|| words.strip_suffix(&["up"])).unwrap_or(words);
    let rest = ADDS.iter().filter_map(|lead| words.strip_prefix(*lead)).min_by_key(|rest| rest.len())?;
    let (numbers, marks): (Vec<&str>, Vec<&str>) = rest.iter().partition(|word| is_number(word));
    let is_list = marks.iter().all(|mark| is_in(", and plus to", mark)) && is_number(rest.first()?) && is_number(rest.last()?);
    (numbers.len() > 1 && !marks.is_empty() && is_list).then(|| numbers.join(" + "))
}

/// Up to so many words that are no number and no mark.
fn name(words: &[&str], most: usize) -> usize {
    words.iter().take(most).take_while(|word| !is_number(word) && !word.ends_with('%') && **word != ",").count()
}

/// "3 boxes at 6.95 each and 2 bags at 4". Without "each" and without a question it
/// could be anything.
fn items(words: &[&str], is_asked: bool) -> Option<String> {
    const LEADS: &[&[&str]] = &[
        &["i", "got"],
        &["i", "have"],
        &["i", "had"],
        &["i", "have", "got"],
        &["i", "bought"],
        &["i", "buy"],
        &["i", "need"],
        &["i", "want"],
        &["i", "ordered"],
        &["i", "order"],
        &["i", "sold"],
        &["i", "sell"],
        &["i", "work"],
        &["we", "had"],
        &["we", "have"],
        &["we", "got"],
        &["we", "bought"],
        &["what", "is"],
        &["what", "are"],
        &["how", "much", "is"],
        &["how", "much", "are"],
        &["how", "many", "minutes", "are"],
        &["how", "many", "minutes", "is"],
        &["how", "many", "hours", "are"],
        &["how", "many", "hours", "is"],
    ];
    let lead = LEADS.iter().filter(|lead| words.starts_with(lead)).map(|lead| lead.len()).max().unwrap_or(0);
    // "How many minutes are 6 meetings of 25 min" takes the minutes as they are.
    let unit = matches!(words, ["how", "many", ..]).then(|| words[2]);
    let mut is_firm = is_asked || unit.is_some();
    let mut rest = &words[lead..];
    let mut sums: Vec<String> = Vec::new();
    while !rest.is_empty() {
        let count = rest.first().filter(|word| is_number(word))?;
        let thing = name(&rest[1..], 4);
        let things = &rest[1..1 + thing];
        let (of, what) = things.split_last()?;
        if what.is_empty() || !["at", "of", "for", "times", "a"].contains(of) && *of != "x" || what.iter().any(|word| is_in("percent am pm o'clock if when", word)) {
            return None;
        }
        rest = &rest[1 + thing..];
        let price = rest.first().filter(|word| is_number(word))?;
        rest = &rest[1..];
        // "25 min each" and "7.5 hours each".
        let in_time = rest.first().and_then(|word| {
            if is_in("min mins minute minutes", word) {
                Some("minutes")
            } else {
                is_in("hour hours hr hrs h", word).then_some("hours")
            }
        });
        match (unit, in_time) {
            (Some(asked), Some(said)) if asked == said => rest = &rest[1..],
            (None, Some(_)) => rest = &rest[1..],
            (None, None) => {}
            _ => return None,
        }
        let each: &[&[&str]] = &[
            &["each"],
            &["apiece"],
            &["a", "piece"],
            &["per", "piece"],
            &["each", "one"],
            &["per", "person"],
            &["per", "one"],
        ];
        if let Some(each) = each.iter().find(|each| rest.starts_with(each)) {
            is_firm = true;
            rest = &rest[each.len()..];
        } else if let ["an" | "a" | "per", unit @ ("hour" | "day" | "week" | "month" | "night"), ..] = rest {
            // "6 hours at 14.50 an hour". Of days it would be another sum.
            if !what.iter().any(|word| word.trim_end_matches('s') == *unit) {
                return None;
            }
            is_firm = true;
            rest = &rest[2..];
        } else if *of == "for" {
            // "3 boxes for 10" may be the price of all three.
            return None;
        }
        sums.push(format!("{count} * {price}"));
        rest = rest.strip_prefix(&[","]).unwrap_or(rest);
        rest = rest.strip_prefix(&["and"]).or_else(|| rest.strip_prefix(&["plus"])).unwrap_or(rest);
    }
    (is_firm && !sums.is_empty()).then(|| sums.join(" + "))
}

/// "I have 1200 and the rent is 745 and the electricity 88", behind which stands
/// "what do I have left".
fn rest_of(words: &[&str]) -> Option<String> {
    const HAVE: &[&[&str]] = &[
        &["i", "have"],
        &["i", "had"],
        &["i", "have", "got"],
        &["i", "got"],
        &["i", "earn"],
        &["i", "make"],
        &["i", "get"],
        &["i", "start", "with"],
        &["we", "have"],
        &["we", "had"],
        &["my", "budget", "is"],
        &["there", "is"],
        &["there", "are"],
        &["from"],
        &["of"],
        &["with"],
        &["i", "pay", "with"],
    ];
    const SPENT: &str = "and but , minus less then i we spend spent spending pay paid use used buy bought give gave is are costs cost was for on the a an my goes to takes take away off it after that of";
    let words = words.strip_prefix(&["if"]).unwrap_or(words);
    let lead = HAVE.iter().filter(|lead| words.starts_with(lead)).map(|lead| lead.len()).max()?;
    let rest = &words[lead..];
    let (all, mut rest) = (rest.first().filter(|word| is_number(word))?, &rest[1..]);
    let mut sum = all.to_string();
    let mut costs = 0;
    while !rest.is_empty() {
        let before = rest.iter().position(|word| is_number(word));
        let between = &rest[..before.unwrap_or(rest.len())];
        // At most three words name what the money was for. More is a story of its own.
        let others: Vec<&&str> = between.iter().filter(|word| !is_in(SPENT, word)).collect();
        if others.len() > 3
            || others
                .iter()
                .any(|word| word.ends_with('%') || is_in("percent more another get got earn plus each times half not", word))
        {
            return None;
        }
        let Some(at) = before else { break };
        sum = format!("{sum} - {}", rest[at]);
        costs += 1;
        rest = &rest[at + 1..];
        if rest.first().is_some_and(|word| ["percent", "times", "x", "each", "a", "per"].contains(word)) {
            return None;
        }
    }
    (costs > 0).then_some(sum)
}

/// "It costs 120 and it is 30 percent off".
fn cheaper(words: &[&str], is_asked: bool) -> Option<String> {
    let words = words.strip_prefix(&["if"]).unwrap_or(words);
    let first = words.iter().position(|word| is_number(word))?;
    let costs = ["costs", "cost", "is", "was", "for", "at", "of"];
    let (before, rest) = (&words[..first], &words[first + 1..]);
    if before.len() > 5 || !before.last().is_some_and(|word| costs.contains(word)) || before.contains(&",") {
        return None;
    }
    let skip = rest.iter().take_while(|word| is_in("and , but with now it is there are i get minus at", word)).count();
    let (part, used) = share(&rest[skip..])?;
    let sign = match &rest[skip + used..] {
        ["off"] | ["discount"] | ["reduced"] | ["cheaper"] | ["less"] | ["rebate"] => "-",
        ["tax"] | ["vat"] | ["more"] | ["on", "top"] | ["tip"] => "+",
        _ => return None,
    };
    is_asked.then(|| format!("{} {sign} {part}", words[first]))
}

/// "86.40 between 4 of us", "split 47.50 between 4 people" and "200 take away 137.65".
fn between(words: &[&str]) -> Option<String> {
    let words = words.strip_prefix(&["what", "is"]).or_else(|| words.strip_prefix(&["how", "much", "is"])).unwrap_or(words);
    let (is_split, words) = match words {
        ["split" | "divide" | "share", rest @ ..] => (true, rest),
        _ => (false, words),
    };
    let shared: Vec<&str>;
    let (is_split, words) = match words {
        [all, "split" | "shared" | "divided", rest @ ..] => {
            shared = [&[*all], rest].concat();
            (true, &shared[..])
        }
        _ => (is_split, words),
    };
    match words {
        [all, "between" | "among" | "for" | "by" | "with", "the" | "us", count, who @ ..] | [all, "between" | "among" | "by" | "with", count, who @ ..]
            if is_number(all) && is_number(count) =>
        {
            let who = who.strip_suffix(&["each"]).unwrap_or(who);
            let is_people = matches!(who, ["of", "us"] | ["people" | "persons" | "friends" | "kids" | "guys" | "ways"] | ["of", "us", ..]) && who.len() <= 3;
            // "90 by 4" alone is a size.
            (is_people || who.is_empty() && is_split).then(|| format!("{all} / {count}"))
        }
        [all, "take", "away", part] | [all, "without", part] if is_number(all) && is_number(part) => Some(format!("{all} - {part}")),
        _ => None,
    }
}

/// "Dinner was 84 and we are 3", behind which stands "how much each".
fn for_each(words: &[&str]) -> Option<String> {
    const EACH: &[&str] = &[
        "how much each",
        "how much is that each",
        "what does each pay",
        "how much per person",
        "how much does everybody pay",
        "how much does everyone pay",
        "what does everyone pay",
    ];
    let story = told(words, EACH)?;
    let first = story.iter().position(|word| is_number(word)).filter(|at| (1..=5).contains(at))?;
    let rest = story[first + 1..].strip_prefix(&[","]).unwrap_or(&story[first + 1..]);
    let rest = rest.strip_prefix(&["and"]).unwrap_or(rest);
    match rest {
        ["we", "are" | "were", count]
        | ["we", "are" | "were", count, "people"]
        | ["there", "are" | "were", count, "of", "us"]
        | ["for" | "between", count, "people"]
        | ["there", "are" | "were", count, "people"]
            if ["is", "was", "costs", "cost"].contains(&story[first - 1]) && is_number(count) =>
        {
            Some(format!("{} / {count}", story[first]))
        }
        _ => None,
    }
}

/// "37 times 48 how much is" and "from 1250 the 19 percent what is".
fn turned_round(words: &[&str]) -> Option<String> {
    let rest = [&["how", "much", "is"][..], &["what", "is"], &["how", "much", "makes"], &["how", "much"]]
        .iter()
        .find_map(|end| words.strip_suffix(*end))?;
    let rest = rest.strip_suffix(&[","]).unwrap_or(rest);
    if let ["from" | "of", all, more @ ..] = rest {
        let more = more.strip_prefix(&["the"]).unwrap_or(more);
        let (part, used) = share(more)?;
        return (is_number(all) && used == more.len()).then(|| format!("{part} of {all}"));
    }
    is_plain_sum(rest).then(|| rest.join(" "))
}

/// "Is 2028 a leap year". The days of the year tell.
fn leaps(words: &[&str]) -> Option<String> {
    match words {
        ["is" | "was" | "will", year, "a", "leap", "year"] | ["will", year, "be", "a", "leap", "year"] if year.len() == 4 && is_number(year) => {
            Some(format!("how many days in {year}"))
        }
        _ => None,
    }
}

/// Whether somebody wants one money in another: "45 dollars in euros".
pub fn is_exchange(request: &str) -> bool {
    let words = words_of(request);
    let is_money = |word: &str| is_in(MONEY, word) || is_in("yen pounds krona kroner rupees pesos jpy cad aud sek nok dkk inr", word);
    words
        .windows(3)
        .any(|run| is_money(&run[0]) && ["in", "to", "into"].contains(&run[1].as_str()) && is_money(&run[2]))
        && words.iter().any(|word| is_number(word) || ["a", "one"].contains(&word.as_str()))
}

/// Numbers and signs, and nothing that the sums do not read themselves.
fn is_plain_sum(words: &[&str]) -> bool {
    let is_sign = |word: &str| is_in("times plus minus x * / + - divided by multiplied percent of", word);
    words.len() >= 3
        && is_number(words[0].trim_end_matches('%'))
        && words.last().is_some_and(|word| is_number(word))
        && words.iter().all(|word| is_number(word.trim_end_matches('%')) || is_sign(word))
        && words.iter().any(|word| is_sign(word))
}

/// "7 x 8 is 56 right" and "is 9 times 7 63". The sum tells whether it is.
fn checked(words: &[&str]) -> Option<String> {
    let sum = match words {
        ["is", sum @ .., guess] if is_number(guess) => sum.strip_suffix(&["equal", "to"]).unwrap_or(sum),
        [front @ .., "right" | "correct" | "yes" | "no" | "true"] => {
            let front = front.strip_suffix(&[","]).unwrap_or(front);
            let at = front.iter().position(|word| ["is", "makes", "=", "equals"].contains(word))?;
            (at + 2 == front.len() && is_number(front[at + 1])).then(|| &front[..at])?
        }
        _ => return None,
    };
    is_plain_sum(sum).then(|| sum.join(" "))
}

/// "The price went from 40 to 50, how many percent is that".
fn grown(words: &[&str]) -> Option<String> {
    let asks = words
        .windows(2)
        .any(|pair| matches!(pair, ["many" | "what", "percent"]) || matches!(pair, ["in", "percent"]));
    let at = words.iter().position(|word| *word == "from")?;
    let [from, "to", to, rest @ ..] = &words[at + 1..] else { return None };
    let is_rest = rest
        .iter()
        .all(|word| is_in(", how many much what percent is that it in was the more less increase decrease growth a an up down", word));
    let is_front = words[..at].len() <= 6 && words[..at].iter().all(|word| !is_number(word) && !is_in("remind volume brightness set move change", word));
    let (one, other) = (from.parse::<f64>().ok()?, to.parse::<f64>().ok()?);
    (asks && is_rest && is_front && one > 0.0 && one != other).then(|| format!("{} as a percent of {from}", units::shown((other - one).abs())))
}

/// "1.5 litres over 8 hours in ml an hour".
fn each_hour(words: &[&str]) -> Option<String> {
    let words = words.strip_prefix(&["what", "is"]).or_else(|| words.strip_prefix(&["how", "much", "is"])).unwrap_or(words);
    let [count, unit, "over" | "in" | "during", hours, "hours" | "hrs" | "h", "in", other, "an" | "per" | "each" | "a", "hour" | "hr"] = words else {
        return None;
    };
    let all = units::turned(count.parse().ok()?, unit, other)?;
    is_number(hours).then(|| format!("{} / {hours}", units::shown(all)))
}

/// "I start at 7.15 tonight and do 12 and a half hours, when do I finish": how many
/// minutes, and the time they start at.
fn ends_at(words: &[&str]) -> Option<(u32, String)> {
    const ASKS: &[&str] = &[
        "when do i finish",
        "when am i done",
        "when will i be done",
        "when will i finish",
        "when is it over",
        "when does it end",
        "when do they end",
        "when do we finish",
        "when are we done",
        "when is it done",
        "when is it ready",
        "when can i go",
        "when can i go home",
        "what time do i finish",
        "what time am i done",
        "what time will i be done",
        "what time will i finish",
        "what time does it end",
        "what time is it over",
        "what time do we finish",
        "what time is it done",
        "what time is it ready",
        "what time can i go home",
        "when am i there",
        "when are we there",
        "when will i be there",
        "when do i get there",
        "when do we get there",
        "when do i arrive",
        "when do we arrive",
        "when does it arrive",
        "what time do i get there",
        "what time do i arrive",
        "what time does it arrive",
        "what time will i be there",
    ];
    const STARTS: &str =
        "if i start it starts is at we begin began started when from my the shift and , meeting film movie show class leave leaves drive set off train bus flight plane go a";
    let story = told(words, ASKS)?;
    // "I leave now and it takes 50 minutes" starts at no time that is said.
    let now = story
        .iter()
        .position(|word| *word == "now")
        .filter(|at| story[..*at].iter().all(|word| is_in(STARTS, word)));
    if let Some(at) = now {
        let rest = &story[at + 1..];
        let skip = rest.iter().take_while(|word| is_in("and , i we do work it takes lasts drive need", word)).count();
        return Some((length_of(&rest[skip..].join(" "))?.round() as u32, String::new()));
    }
    let at = story
        .iter()
        .position(|word| word.starts_with(|c: char| c.is_ascii_digit()) || ["noon", "midnight", "half", "quarter"].contains(word))?;
    if !story[..at].iter().all(|word| is_in(STARTS, word)) {
        return None;
    }
    // The longest run that is a time of day, and then how long it takes.
    let (from, rest) = (1..=4.min(story.len() - at)).rev().find_map(|long| {
        let run = &story[at..at + long];
        let time = time_of(&run.join(" ").replacen('.', ":", usize::from(run[0].contains('.'))))?;
        Some((time, &story[at + long..]))
    })?;
    let skip = rest
        .iter()
        .take_while(|word| is_in("and , i we do work have for it takes lasts is goes on runs tonight today then a", word) && **word != "a")
        .count();
    let long = rest[skip..].join(" ");
    // "3 calls of 45 min" is three times as long.
    let minutes = match &rest[skip..] {
        [count, thing @ .., "of" | "at", each, unit] if (1..=2).contains(&thing.len()) => {
            count.parse::<f64>().ok().or_else(|| number_word(count)?.parse().ok())? * length_of(&format!("{each} {unit}"))?
        }
        _ => length_of(&long).or_else(|| {
            // "12 and a half hours" and "one and a half hours".
            let (count, unit) = long.split_once(" and a half ")?;
            length_of(&format!("{}.5 {unit}", number_word(count).unwrap_or(count)))
        })?,
    };
    (1.0..=48.0 * 60.0).contains(&minutes).then(|| (minutes.round() as u32, from))
}

/// "7:15 tonight" as "19:15".
fn time_of(text: &str) -> Option<String> {
    let now = clock::now()?;
    let wait = clock::wait_for(&text.split(' ').collect::<Vec<_>>(), now)?;
    let at = (now.0 + wait) % (24 * 60);
    Some(format!("{:02}:{:02}", at / 60, at % 60))
}

/// The same question in other words, for what has no number to count with. The cards
/// and the topics are asked about each, and the first that has an answer counts.
pub fn otherwise(request: &str) -> Vec<String> {
    let mut out = Vec::new();
    if request.len() > LONGEST || request.starts_with('/') {
        return out;
    }
    let words = words_of(request);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    // "For 5 minutes" without its time has no word left.
    if words.is_empty() {
        return out;
    }
    let mut add = |words: &[&str]| {
        let text = words.iter().filter(|word| **word != ",").copied().collect::<Vec<_>>().join(" ");
        if words.len() > 1 && !out.contains(&text) {
            out.push(text);
        }
    };
    if let Some(named) = there(&words) {
        add(&named.iter().map(String::as_str).collect::<Vec<_>>());
    }
    if let Some(meant) = time_for_me(&words) {
        add(&meant.split(' ').collect::<Vec<_>>());
    }
    // "I wonder what time it is in Bangkok" without what stands in front.
    let plain = state::plain(request);
    let plain: Vec<&str> = plain.split(' ').collect();
    if plain.len() + 1 < words.len() && OPENS.contains(&plain[0]) && !OPENS.contains(&words[0]) {
        add(&plain);
    }
    let asked = without_talk(&words);
    let turned = in_english(asked, request.trim_end().ends_with('?'));
    let turned: Vec<&str> = turned.iter().flatten().map(String::as_str).collect();
    let asked = if turned.is_empty() { asked } else { &turned };
    add(&turned);
    let Some(usual) = in_order(asked) else {
        // "15 stone in kg, for the form".
        if let Some(mark) = words.iter().position(|word| *word == ",").filter(|at| words.len() - at > 2 && is_number(words[0])) {
            if is_in("for it i my", words[mark + 1]) {
                add(&words[..mark]);
            }
        }
        let bare = without_fillers(asked);
        if (bare.len() < words.len() || asked.len() < words.len()) && asked.first().is_some_and(|word| OPENS.contains(word)) {
            add(asked);
            add(&bare);
        }
        return out;
    };
    let usual: Vec<&str> = usual.iter().map(String::as_str).collect();
    add(&usual);
    add(&without_fillers(&usual));
    out
}

/// "My sister lives in Auckland, what time is it there" with the city in the question.
fn there(words: &[&str]) -> Option<Vec<String>> {
    let mark = words.iter().position(|word| *word == ",")?;
    let (before, rest) = (&words[..mark], &words[mark + 1..]);
    let rest = rest.strip_prefix(&["so"]).or_else(|| rest.strip_prefix(&["and"])).unwrap_or(rest);
    let at = rest.iter().position(|word| *word == "there").filter(|_| rest.contains(&"time") || rest[0] == "is")?;
    let city = (0..before.len()).filter(|at| is_in("in to from at", before[*at])).find_map(|at| {
        let all = &before[at + 1..];
        (1..=all.len().min(4)).rev().map(|most| &all[..most]).find(|city| matches!(facts::city(city), Took::Yes(_)))
    })?;
    Some(owned(&join(&[&rest[..at], &["in"], city, &rest[at + 1..]])))
}

/// "My meeting is at 4pm New York time, when is that for me". The time of day stands in
/// front of the city.
fn time_for_me(words: &[&str]) -> Option<String> {
    let text = words.join(" ");
    if !["for me", "here", "my time", "for us", "our time"].iter().any(|end| text.ends_with(end)) || !words.iter().any(|word| is_in("what when which", word)) {
        return None;
    }
    let end = words
        .iter()
        .position(|word| *word == "time")
        .filter(|end| *end > 1 && !is_in("what which the my", words[end - 1]))?;
    (1..end).rev().take(4).find_map(|at| {
        let (time, city) = (words[at - 1], &words[at..end]);
        let is_time = time.starts_with(|c: char| c.is_ascii_digit()) || ["noon", "midnight", "am", "pm"].contains(&time);
        let time = if ["am", "pm"].contains(&time) {
            format!("{}{time}", words.get(at.checked_sub(2)?)?)
        } else {
            time.into()
        };
        (is_time && matches!(facts::city(city), Took::Yes(_))).then(|| format!("what time is {time} in {} here", city.join(" ")))
    })
}

/// The questions of "what time is it, and how much battery is left" and of "battery and
/// wifi status", each on its own. Who answers has to know all of them.
pub fn several(request: &str) -> Option<Vec<String>> {
    if request.len() > LONGEST || request.starts_with('/') {
        return None;
    }
    let words = words_of(request);
    let words: Vec<&str> = words.iter().map(String::as_str).filter(|word| !is_in("please pls thanks", word)).collect();
    let mut parts: Vec<Vec<&str>> = words
        .split(|word| is_in(", and & also plus", word))
        .filter(|part| !part.is_empty())
        .map(<[&str]>::to_vec)
        .collect();
    if !(2..=3).contains(&parts.len()) || parts.iter().any(|part| part.len() > 9) {
        return None;
    }
    // "The theme and the font" have the "what is" of the first, and "battery and wifi
    // status" the last word of the last.
    let lead: Option<[&str; 2]> = match parts[0][..] {
        [what @ ("what" | "which"), is @ ("is" | "are"), ..] => Some([what, is]),
        ["tell", "me", ..] | ["show", "me", ..] => Some(["what", "is"]),
        _ => None,
    };
    let last = parts
        .last()
        .and_then(|part| part.last().copied())
        .filter(|word| is_in("status level percentage state", word));
    for part in &mut parts {
        if part.len() > 2 && matches!(part[..2], ["tell" | "show", "me"]) {
            part.drain(..2);
        }
        if let Some(lead) = lead.filter(|_| !OPENS.contains(&part[0])) {
            part.splice(..0, lead);
        } else if let Some(last) = last.filter(|last| part.len() <= 2 && part.last() != Some(last)) {
            part.push(last);
        }
    }
    Some(parts.iter().map(|part| part.join(" ")).collect())
}

/// What is said around the question: "what day is it, I lost track after nights" and
/// "I took a screenshot, where is it".
fn without_talk<'a>(words: &'a [&'a str]) -> &'a [&'a str] {
    let mut words = words;
    let opens = |words: &[&str]| words.first().is_some_and(|word| OPENS.contains(word));
    if opens(words) {
        // One word behind a comma may be a part of the name: "in paris, texas".
        let mark = (3..words.len()).find(|at| words[*at] == "," && words.len() - at > 2);
        // "I have" is a part of "which gpu do i have". "I have lost" is not.
        let remark = (3..words.len().saturating_sub(1)).find(|at| {
            let (before, rest) = (words[at - 1], &words[*at..]);
            let is_told = |next: &str| next.ends_with("ed") && next != "connected" || is_in("lost been forgotten had", next);
            !is_in("do did have am what which", before)
                && match rest {
                    ["i", "have", next, ..] => is_told(next),
                    ["i", "forgot" | "lost" | "need" | "keep" | "want", ..] => true,
                    _ => false,
                }
        });
        words = &words[..mark.unwrap_or(words.len()).min(remark.unwrap_or(words.len()))];
        // "Or not" asks nothing more.
        let or = (2..words.len()).find(|at| matches!(words[*at..], ["or", "not" | "no" | "nah" | "what"] | ["or", "is" | "am" | "are", ..]));
        return &words[..or.unwrap_or(words.len())];
    }
    words
}

const FULL: &str = "nearly almost getting already yet close about half completely totally";

fn without_fillers<'a>(words: &[&'a str]) -> Vec<&'a str> {
    words
        .iter()
        .enumerate()
        .filter(|(at, word)| {
            let next = words.get(at + 1).copied().unwrap_or("");
            !(is_in("even again really actually just", word) || is_in(FULL, word) && ["full", "empty", "connected"].contains(&next))
        })
        .map(|(_, word)| *word)
        .collect()
}

fn owned(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

fn join<'a>(parts: &[&[&'a str]]) -> Vec<&'a str> {
    parts.concat()
}

/// The question in the order that English has for it. Who learned it as a second
/// language keeps the one of the first: "what hour is now" and "where go the
/// screenshots". `None` if it is in order. `asks` is for a question mark behind it.
fn in_english(words: &[&str], asks: bool) -> Option<Vec<String>> {
    const COMPUTERS: &str = "computer laptop pc machine notebook desktop system";
    const DOES: &str = "has have got";
    let named = |word: &str| is_in("the my this that our", word);
    // "This box" and "my rig" are the computer.
    let mut said: Vec<&str> = words.to_vec();
    for at in 1..said.len() {
        if is_in("this my", said[at - 1]) && is_in("box rig tower workstation device unit", said[at]) {
            said[at] = "computer";
        }
    }
    // "144hz" is a number and what it counts.
    let rates: Vec<(usize, &str)> = said
        .iter()
        .enumerate()
        .filter_map(|(at, word)| Some((at, word.strip_suffix("hz").filter(|number| is_number(number))?)))
        .collect();
    for (at, number) in rates.into_iter().rev() {
        said.splice(at..=at, [number, "hz"]);
    }
    for at in 1..said.len() {
        let is_time = is_in("what which", said[at - 1]) || at > 2 && said[at - 1] == "the" && is_in("is tell know me", said[at - 2]);
        if said[at] == "hour" && is_time {
            said[at] = "time";
        }
    }
    let out: Vec<&str> = match said[..] {
        // "What time is in Mexico City" and "which day is now".
        [what @ ("what" | "which"), thing @ ("time" | "day" | "date"), "is", ref rest @ ..]
            if rest.first().is_some_and(|word| is_in("now in over here right at currently there", word)) =>
        {
            join(&[&[if thing == "time" { "what" } else { what }, thing, "is", "it"], rest])
        }
        // "What is now the time in Lima" and "how is the time there".
        ["what" | "how", "is", "now", "the", ref rest @ ..] if !rest.is_empty() => join(&[&["what", "is", "the"], rest]),
        ["how", "is", "the", "time", ref rest @ ..] => join(&[&["what", "is", "the", "time"], rest]),
        ["which", "time", ref rest @ ..] if !rest.is_empty() && said != words => join(&[&["what", "time"], rest]),
        ["which", "time", "is", "it", ref rest @ ..] => join(&[&["what", "time", "is", "it"], rest]),
        ["what" | "which", "time", "is", "there", "in", ref city @ ..] if !city.is_empty() => join(&[&["what", "time", "is", "it", "in"], city]),
        ["what", "time", "is"] | ["what", "time", "we", "have"] => vec!["what", "time", "is", "it"],
        // "How late it is in Moscow" and "the screen is how bright".
        ["how", much, "it", "is", ref rest @ ..] => join(&[&["how", much, "is", "it"], rest]),
        [ref thing @ .., is @ ("is" | "are"), "how", much] if (1..=3).contains(&thing.len()) && !OPENS.contains(&thing[0]) => join(&[&["how", much, is], thing]),
        // "What's 30 days from now".
        ["what", "is", number, long @ ("day" | "days" | "week" | "weeks" | "month" | "months"), "from", "now"] => vec!["what", "day", "is", number, long, "from", "now"],
        // "How many is 15 kilometers in miles".
        ["how", "many", "is", number, ref rest @ ..] if is_number(number) => join(&[&["how", "much", "is", number], rest]),
        // "How many days has February".
        ["how", "many", days @ ("days" | "weeks"), "has" | "does", ref month @ ..]
            if (1..=4).contains(&month.len()) && !is_in(COMPUTERS, month.last().unwrap_or(&"")) && !is_in("it this", month[0]) =>
        {
            let month: Vec<&str> = month.iter().filter(|word| !is_in("have this year", word)).copied().collect();
            join(&[&["how", "many", days, "in"], &month])
        }
        // "What time have we" and "what time do we have".
        ["what" | "which", "time", "have" | "do", "we" | "you" | "i", ref rest @ ..] if rest.len() <= 2 && rest.iter().all(|word| is_in("have got now", word)) => {
            vec!["what", "time", "is", "it"]
        }
        // "Where go the screenshots" and "where are saved my recordings".
        ["where", "go" | "goes" | "stay" | "stays" | "land" | "lands", ref thing @ ..] if thing.len() > 1 && named(thing[0]) => join(&[&["where", "do"], thing, &["go"]]),
        ["where", is @ ("is" | "are"), how @ ("saved" | "stored" | "kept" | "going"), ref thing @ ..] if thing.len() > 1 && named(thing[0]) => {
            join(&[&["where", is], thing, &[how]])
        }
        // "How is called this theme".
        ["how", is @ ("is" | "are"), "called" | "named", ref thing @ ..] if thing.len() > 1 => join(&[&["what", is], thing, &["called"]]),
        ["how", is @ ("is" | "are"), ref thing @ .., "called" | "named"] if !thing.is_empty() => join(&[&["what", is], thing, &["called"]]),
        ["how", "is", "the", "name", ref rest @ ..] if !rest.is_empty() => join(&[&["what", "is", "the", "name"], rest]),
        // "How much memory has this computer" and "which processor has my laptop".
        ["what" | "which" | "how", ref thing @ .., has, the, computer] if (1..=3).contains(&thing.len()) && is_in(DOES, has) && named(the) && is_in(COMPUTERS, computer) => {
            join(&[&[said[0]], thing, &["does", the, computer, "have"]])
        }
        // "How much space have i left" and "which gpu have i".
        ["what" | "which" | "how", ref thing @ .., "have", "i"] if (1..=3).contains(&thing.len()) => join(&[&[said[0]], thing, &["do", "i", "have"]]),
        ["how", "much" | "many", ref thing @ .., "have", "i", last] if (1..=3).contains(&thing.len()) => join(&[&said[..2], thing, &["do", "i", "have", last]]),
        // "The computer is updated?" With the mark it asks.
        [ref thing @ .., is @ ("is" | "are"), how] if asks && (1..=3).contains(&thing.len()) && !OPENS.contains(&thing[0]) && (is_state(how) || is_in(BEING, how)) => {
            let thing: Vec<&str> = if named(thing[0]) { thing.to_vec() } else { join(&[&["the"], thing]) };
            join(&[&[is], &thing, &[how]])
        }
        _ => said.clone(),
    };
    (out != words).then(|| owned(&out))
}

/// More that a thing can be. Without a question mark it tells how something is.
const BEING: &str = "on off open running working online offline low ready active loud high hidden enabled disabled locked outdated hot";

/// The question in the order and the words that the cards know. `None` if nothing of
/// it is known to be otherwise.
fn in_order(words: &[&str]) -> Option<Vec<String>> {
    const IS: &[&str] = &["is", "are"];
    let text = words.join(" ");
    let made = |text: String| Some(text.split(' ').map(String::from).collect());
    let has = |list: &str| words.iter().any(|word| is_in(list, word));
    if let ["i", "cant" | "can't" | "cannot" | "couldn't", "find", "my" | "the", thing @ ("screenshots" | "recordings" | "downloads")] = words {
        return made(format!("where are my {thing}"));
    }
    // "Picture of the screen" is what a screenshot is called by who has no word for it.
    for shot in ["picture", "photo", "image", "pic"] {
        let is_shot = ["of the screen", "of my screen"].iter().any(|of| text.contains(of)) && has(shot);
        if words[0] == "where" && is_shot {
            return made("where is my last screenshot".into());
        }
    }
    if matches!(words, ["where", "is" | "did", ..]) && (has("screenshot") || text.contains("screen shot")) && has("go is") && !has("saved stored folder folders kept") {
        return made("where is my last screenshot".into());
    }
    if text.contains("screenshot") && text.ends_with("where is it") || text.contains("screenshot") && text.ends_with("where did it go") {
        return made("where is my last screenshot".into());
    }
    let is_mine = has("my") && !has("phone camera icloud google screen theme");
    if words[0] == "where" && is_mine && has("photos photographs pictures pics") && matches!(words[1], "are" | "did" | "have") {
        return made("open my pictures folder".into());
    }
    // "I copied a number before, where is it".
    if has("copied") && ["where is it", "where did it go", "want it back", "need it back"].iter().any(|asks| text.contains(asks)) {
        return made("open the clipboard history".into());
    }
    // "What is this computer, what kind is it".
    if let ["what", "is", "this", "computer" | "laptop" | "pc" | "machine", ..] = words {
        return made("what computer is this".into());
    }
    // "My neighbour says I am on the wrong wifi, which one am I on".
    if has("wifi wi-fi network") && words.ends_with(&["which", "one", "am", "i", "on"]) {
        return made("which wifi am i on".into());
    }
    if let [.., "am", "i", "connected" | "online"] | [.., "am", "i", "even" | "still", "connected" | "online"] = words {
        return (words.len() > 4 && has("internet wifi wi-fi network connection")).then(|| owned(&["am", "i", "online"]));
    }
    // "Is this thing nearly full". Only the disk fills up.
    if let ["is", "this" | "the" | "my", "thing" | "computer" | "laptop" | "pc" | "machine", rest @ ..] = words {
        if matches!(rest, ["full"]) || matches!(rest, [much, "full"] if is_in(FULL, much)) {
            return made("is my disk full".into());
        }
    }
    // "How much place is free on the disk" and "how much free place have I".
    if words.starts_with(&["how", "much"]) && has("place") && has("free left") {
        return Some(words.iter().map(|word| if *word == "place" { "space".into() } else { word.to_string() }).collect());
    }
    // "How much longer do the eggs need" asks for the timer of the eggs.
    let long = words
        .strip_prefix(&["how", "much", "longer"])
        .or_else(|| words.strip_prefix(&["how", "long"]))
        .or_else(|| words.strip_prefix(&["how", "much", "time"]));
    let long = long.map(|long| long.strip_suffix(&["left"]).or_else(|| long.strip_suffix(&["still"])).unwrap_or(long));
    if let Some(["do" | "does" | "have" | "has", "the" | "my", thing @ .., "need" | "have" | "got" | "take"]) = long {
        const LASTING: &str =
            "battery laptop computer update download charge disk screen screensaver lock movie film song video meeting trip drive flight train way it build install";
        if (1..=2).contains(&thing.len()) && !thing.iter().any(|word| is_in(LASTING, word)) {
            return made(format!("how long left on the {}", thing.join(" ")));
        }
    }
    // "What's the time in Sydney and what date". The answer has both.
    for more in [
        " and what date",
        " and the date",
        " and what day",
        " and what is the date",
        " and date",
        " and what date is it",
        " and what day is it",
    ] {
        if let Some(front) = text.strip_suffix(more).filter(|front| front.contains(" time") && front.contains(" in ")) {
            return made(front.into());
        }
    }
    // "What day we have today"
    if let ["what" | "which", thing @ ("day" | "date"), "do" | "we", .., "have" | "got"] = words.strip_suffix(&["today"]).unwrap_or(words) {
        return (words.len() <= 6).then(|| owned(&["what", thing, "is", "it", "today"]));
    }
    // "On what day does christmas fall".
    if let ["on", rest @ ("what" | "which"), more @ ..] = words {
        return made([&[*rest], more].concat().join(" "));
    }
    // "Is it listening on the webcam mic or the headset".
    if words[0] == "is" && has("listening recording") && has("mic microphone webcam headset") && words.len() <= 11 && !has("screen") {
        return made("which microphone is in use".into());
    }
    let first = words.iter().position(|word| *word == ",").unwrap_or(words.len());
    let part = &words[..first];
    // "The sound is going where" and "the reminders are where".
    if let [thing @ .., is, doing, "where"] = part {
        if IS.contains(is) && ["going", "coming"].contains(doing) && (1..=3).contains(&thing.len()) {
            return made(format!("where {is} {} {doing}", with_the(thing)));
        }
    }
    // "The battery, is it full" names the thing first.
    if let Some(asked) = named_first(words) {
        return made(asked);
    }
    // "The battery, how full is it".
    if let Some(["how", how, "is", "it"]) = words.get(first + 1..) {
        if (1..=3).contains(&part.len()) && !OPENS.contains(&part[0]) {
            return made(format!("how {how} is {}", with_the(part)));
        }
    }
    // "Wifi is connected or no" and "the memory is full? The computer is slow".
    let asked = part.iter().position(|word| *word == "or").map_or(part, |or| &part[..or]);
    if let [thing @ .., is, how] = asked {
        let is_asked = asked.len() < part.len() || first < words.len();
        if is_asked && IS.contains(is) && (1..=3).contains(&thing.len()) && !OPENS.contains(&thing[0]) && (is_state(how) || is_in(BEING, how)) {
            return made(format!("{is} {} {}", with_the(thing), how));
        }
    }
    // "The disk how full is it" and "weather today how is it".
    if let [thing @ .., "how", "is", "it"] = part {
        if (1..=3).contains(&thing.len()) && !OPENS.contains(&thing[0]) {
            return made(format!("how is {}", with_the(thing)));
        }
    }
    None
}

/// How a thing of the desktop can be. A slip counts as well.
fn is_state(word: &str) -> bool {
    const STATES: &[&str] = &["full", "connected", "charged", "charging", "muted", "empty", "updated", "paired"];
    STATES.contains(&word) || STATES.iter().any(|state| crate::request::is_near(word, state))
}

fn with_the(words: &[&str]) -> String {
    let is_named = ["the", "my", "this"].contains(&words[0]);
    format!("{}{}", if is_named { "" } else { "the " }, words.join(" "))
}

/// "The night light, is it on" as "is the night light on".
fn named_first(words: &[&str]) -> Option<String> {
    let first = words.iter().position(|word| *word == ",").filter(|at| (1..=3).contains(at))?;
    let part = &words[..first];
    let ["is" | "are", "it" | "they", how @ ..] = &words[first + 1..] else { return None };
    // "Lock, is it late" starts with an order.
    let is_thing = ["the", "my", "this"].contains(&part[0]) || is_in("wifi wi-fi bluetooth sound battery mic microphone vpn dnd disk memory nightlight", part[0]);
    let is_how = (1..=3).contains(&how.len()) && how.iter().any(|word| is_state(word) || is_in("on off low loud", word));
    (is_thing && is_how).then(|| format!("is {} {}", with_the(part), how.join(" ")))
}

/// The question in "the night light, is it on". No card may take it for an order.
pub fn of_a_thing(request: &str) -> Option<String> {
    if request.len() > LONGEST || !request.contains([',', '?', '.', ':']) {
        return None;
    }
    let words = words_of(request);
    named_first(&words.iter().map(String::as_str).collect::<Vec<_>>())
}

/// The first of the other ways that the desktop has a whole answer to. `None` if the
/// question has one as it is.
pub fn by_topic(request: &str) -> Option<String> {
    // "My mic, is it muted" without the thing in front would be about the sound.
    if let Some(way) = of_a_thing(request) {
        return Some(way);
    }
    if state::is_told(request) {
        return None;
    }
    otherwise(request).into_iter().find(|way| state::is_told(way))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_story_with_numbers_is_a_sum() {
        for (request, wanted) in [
            ("I got 3 boxes at 6.95 each, what does that come to", "3 * 6.95"),
            ("4 coffees at 3.20 each", "4 * 3.20"),
            ("how much is 2 tickets at \u{20ac}12 each and 3 drinks at \u{20ac}4 each", "2 * 12 + 3 * 4"),
            ("how many minutes are 6 meetings of 25 min", "6 * 25"),
            ("3.5 days at 7.5 hours each", "3.5 * 7.5"),
            ("I have 1200 and the rent is 745 and the electricity 88, what do I have left", "1200 - 745 - 88"),
            ("i have 500 and spend 137, what is left", "500 - 137"),
            ("how much do i have left if i have 1,500 euros and pay 420 for rent", "1500 - 420"),
            ("if it costs 120 and its 30 percent off how much do i pay", "120 - 30%"),
            ("a jacket is $80 with 25% off, how much is that", "80 - 25%"),
            ("split 47.50 between 4 ppl", "47.50 / 4"),
            ("86.40 between 4 of us", "86.40 / 4"),
            ("200 take away 137.65", "200 - 137.65"),
            ("37 times 48 how much is", "37 times 48"),
            ("from 1250 the 19 percent what is", "19% of 1250"),
            ("7 x 8 is 56 right?", "7 x 8"),
            ("is 9 times 7 63", "9 times 7"),
            ("price went from 40 to 50, how many percent is that", "10 as a percent of 40"),
            ("i work 6 hours at 14.50 an hour, what does that make", "6 * 14.50"),
            ("120 euros shared between 5 people", "120 / 5"),
            ("is 15 percent of 80 12", "15 percent of 80"),
            ("dinner was 84 and we are 3, how much each", "84 / 3"),
            ("whats 1.5 litres over 8 hours in ml an hour", "1500 / 8"),
            ("add up 12, 30 and 45", "12 + 30 + 45"),
            ("the sum of 4, 5 and 6", "4 + 5 + 6"),
            ("What is 1,249 plus VAT at 20%?", "1249 + 20%"),
            ("80 with 19 percent tax", "80 + 19%"),
            ("what do i get if i split 84 by 6", "84 / 6"),
        ] {
            assert_eq!(counted(request), Some(format!("what is {wanted}")), "{request}");
        }
    }

    #[test]
    fn the_order_of_another_language_is_put_right() {
        for (request, wanted) in [
            ("what is the hour now", "what is the time now"),
            ("what time is in mexico city", "what time is it in mexico city"),
            ("what hour is", "what time is it"),
            ("how late it is in moscow", "how late is it in moscow"),
            ("where go the screenshots", "where do the screenshots go"),
            ("where are saved my recordings", "where are my recordings saved"),
            ("how is called this theme", "what is this theme called"),
            ("how much memory has this computer", "how much memory does this computer have"),
            ("how many memory have i", "how many memory do i have"),
            ("the computer is updated?", "is the computer updated"),
            ("bluetooth is on?", "is the bluetooth on"),
            ("how long has this box been up", "how long has this computer been up"),
            ("is my screen at 144hz", "is my screen at 144 hz"),
            ("my sister lives in auckland, what time is it there", "what time is it in auckland"),
            ("my meeting is at 4pm new york time, when is that for me", "what time is 4pm in new york here"),
            ("the night light is on or no", "is the night light on"),
        ] {
            assert!(otherwise(request).iter().any(|way| way == wanted), "{request}: {:?}", otherwise(request));
        }
        for request in ["the computer is updated", "bluetooth on", "where is firefox", "turn the night light on"] {
            assert_eq!(otherwise(request), [] as [&str; 0], "{request}");
        }
    }

    #[test]
    fn two_questions_in_one_are_taken_apart() {
        for (request, wanted) in [
            ("what time is it, and how much battery is left", Some(vec!["what time is it", "how much battery is left"])),
            ("battery and wifi status please", Some(vec!["battery status", "wifi status"])),
            ("what is the theme and the font", Some(vec!["what is the theme", "what is the font"])),
            ("what time is it", None),
        ] {
            let wanted = wanted.map(|parts| parts.iter().map(|part| part.to_string()).collect::<Vec<_>>());
            assert_eq!(several(request), wanted, "{request}");
        }
    }

    #[test]
    fn a_leap_year_and_money_of_two_countries_are_known() {
        assert_eq!(counted("is 2028 a leap year").as_deref(), Some("how many days in 2028"));
        assert_eq!(counted("was 1900 a leap year").as_deref(), Some("how many days in 1900"));
        for (request, is) in [
            ("45 dollars in euros", true),
            ("whats 100 usd to eur", true),
            ("5 pounds in kg", false),
            ("open my euros sheet", false),
        ] {
            assert_eq!(is_exchange(request), is, "{request}");
        }
    }

    #[test]
    fn what_ends_when_is_counted_from_its_start() {
        for (request, wanted) in [
            (
                "if i start at 7.15 tonight and do 12 and a half hours when do i finish",
                "what time is 12 hours 30 minutes after 19:15",
            ),
            ("its 14:10 and i have 3 calls of 45 min, when am i done", "what time is 2 hours 15 minutes after 14:10"),
            ("if i leave now and it takes 50 minutes when am i there", "what time is it in 50 minutes"),
            (
                "the train leaves at 17:10 and takes 95 minutes, when does it arrive",
                "what time is 1 hour 35 minutes after 17:10",
            ),
            ("the film starts at 20:30 and takes 2 hours, when is it over", "what time is 2 hours after 20:30"),
        ] {
            assert_eq!(counted(request).as_deref(), Some(wanted), "{request}");
        }
    }

    /// What is not understood to its end is no sum: an order, a timer, or a number with
    /// a word beside it that could change the result.
    #[test]
    fn other_numbers_are_no_story() {
        for request in [
            "remind me in 20 minutes",
            "remind me at 3 to buy 2 boxes",
            "set the volume to 40",
            "move 3 windows to workspace 2",
            "3 boxes for 10 what does that come to",
            "i have 500 and get 20 more each day, what is left",
            "i have 500 and spend half, what is left",
            "i have 500 and spend 20 percent, what is left",
            "brightness from 40 to 50",
            "take a screenshot in 5 seconds",
            "split the screen between 2 windows",
            "how much is 3 boxes",
            "i work 6 days at 14.50 an hour, what does that make",
            "a timer for 5 minutes and one for 10",
            "open 3 terminals at 50 each",
            "wake me at 7",
            "45 dollars in euros",
            "is workspace 2 empty",
            "when am i done at 5",
            "when do i finish",
            "90 by 4",
        ] {
            assert_eq!(counted(request), None, "{request}");
        }
    }

    #[test]
    fn a_question_is_put_in_the_usual_words() {
        for (request, wanted) in [
            ("what day is it ive lost track after nights", "what day is it"),
            ("what time is it in tokyo, collab call later", "what time is it in tokyo"),
            ("is there an update for the computer or is it all good", "is there an update for the computer"),
            ("is my system up to date or not", "is my system up to date"),
            ("is the disk nearly full", "is the disk full"),
            ("is this thing nearly full", "is my disk full"),
            ("the battery, is it full?", "is the battery full"),
            ("wifi is conected or no?", "is the wifi conected"),
            ("the memory is full? computer goes slow", "is the memory full"),
            ("sound is going where", "where is the sound going"),
            ("how much place is free on the disk", "how much space is free on the disk"),
            ("how much longer do the eggs need", "how long left on the eggs"),
            ("how long do the eggs have", "how long left on the eggs"),
            ("where did the picture of the screen go", "where is my last screenshot"),
            ("i took a screenshot, where is it", "where is my last screenshot"),
            ("what's the time in sydney and what date", "what is the time in sydney"),
            ("my neighbour says I am on the wrong wifi, which one am I on", "which wifi am i on"),
            ("what day is it even", "what day is it"),
            ("15 stone in kg, for the form", "15 stone in kg"),
            ("the battery, how full is it", "how full is the battery"),
            ("where did that screen shot go", "where is my last screenshot"),
            ("where is the picture i just took of my screen", "where is my last screenshot"),
            ("i cant find my screenshots", "where are my screenshots"),
        ] {
            assert!(otherwise(request).iter().any(|way| way == wanted), "{request}: {:?}", otherwise(request));
        }
    }

    #[test]
    fn a_thing_that_is_named_first_is_asked_about() {
        assert_eq!(of_a_thing("the night light, is it on").as_deref(), Some("is the night light on"));
        assert_eq!(of_a_thing("Bluetooth, is it on?").as_deref(), Some("is the bluetooth on"));
        assert_eq!(by_topic("my mic, is it muted").as_deref(), Some("is my mic muted"));
        for request in ["lock the screen, is it late", "turn the night light on", "night light, on", "the bar, put it on top"] {
            assert_eq!(of_a_thing(request), None, "{request}");
        }
    }

    #[test]
    fn what_could_change_the_answer_stays() {
        for request in [
            "what time is it in paris, texas",
            "is it full",
            "which gpu do i have",
            "how long does the update take",
            "how long do i have",
            "how long does the battery have left",
            "the sound is too loud",
            "the battery is full",
            "where are the photos from my phone",
            "where did my windows go",
            "what wifi am i on",
            "close firefox or not",
            "lock the screen, is it late",
        ] {
            assert_eq!(otherwise(request), Vec::<String>::new(), "{request}");
        }
    }
}
