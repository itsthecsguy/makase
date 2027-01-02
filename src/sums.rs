//! Sums: numbers, `+ - * /`, brackets and "percent of". No names and no units.
//!
//! The card is `ask.sum`, and it fills `Slot::Sum`. A sum is worked out in
//! fractions of whole numbers, so `0.1 + 0.2` is 0.3 and no rounding hides.

use crate::cards::Value;
use crate::slot::{number_word, Took};
use crate::units;

/// The most brackets and minus signs in each other.
const DEEPEST: usize = 30;
/// The longest sum, in letters.
const LONGEST: usize = 200;
/// The longest number, in digits.
const DIGITS: usize = 18;

/// True for a request with a sum that has brackets. Its words keep what stands
/// around them, a question mark at the end included. Any other word of a request
/// comes without its brackets, and `(3 + 4) * 2` would be 11.
pub fn has_brackets(request: &str) -> bool {
    if request.len() > 2 * LONGEST || !request.contains('(') || !request.contains(|c: char| c.is_ascii_digit()) {
        return false;
    }
    let words: Vec<&str> = request.split(' ').collect();
    let some = |start: usize| (start + 1..=words.len()).any(|end| words[start..end].iter().any(|word| word.contains('(')) && is_sum(&words[start..end]));
    (0..words.len()).any(some)
}

/// "15% of 80". The id is the sum as it was typed, and so is what the user
/// reads. Words that are no sum from end to end are `Took::No`, so "what is the
/// capital of France" is left to others.
pub fn sum(words: &[&str]) -> Took {
    if !is_sum(words) && !(2..=8).contains(&words.len()) {
        return Took::No;
    }
    let text = words.join(" ");
    if !is_sum(words) && units::answer(bare(&text)).is_none() && under_a_root(bare(&text)).is_none() && share(bare(&text)).is_none() {
        return Took::No;
    }
    let typed = bare(&words.join(" ")).to_string();
    Took::Yes(Value { id: typed.clone(), says: typed })
}

/// "15% of 80 is 12." `None` for what is no sum.
pub fn answer(typed: &str) -> Option<String> {
    let typed = bare(typed);
    if let Some(turned) = units::answer(typed) {
        return Some(turned);
    }
    if let Some(number) = under_a_root(typed) {
        return Some(format!(
            "{typed} is {}{}.",
            if number.sqrt().fract() == 0.0 { "" } else { "about " },
            units::shown(number.sqrt())
        ));
    }
    if let Some((part, all)) = share(typed) {
        let about = part * 100.0 / all;
        return Some(format!("{} is {} percent of {}.", units::shown(part), units::shown(about), units::shown(all)));
    }
    Some(match worked_out(typed)? {
        Ok(result) => format!("{typed} is {}.", result.shown()),
        Err(Fault::Zero) => "Nothing can be divided by zero.".into(),
        Err(Fault::TooBig) => "That number is too big for Makase.".into(),
    })
}

/// A sum without the marks that end a sentence.
fn bare(text: &str) -> &str {
    let text = text.trim().trim_end_matches(['?', '!', '.', ',', ':', '=', ' ']);
    // Every sum comes out as a decimal.
    text.strip_suffix(" as a decimal").unwrap_or(text)
}

/// The part and the whole of "40 as a percent of 250", "percent is 30 of 120" and
/// "percent of 120 is 30". The last two stand behind "what".
fn share(text: &str) -> Option<(f64, f64)> {
    let text = text.to_lowercase().replace("percentage", "percent").replace('%', " percent").replace("  ", " ");
    let (part, all) = match text.strip_prefix("percent ") {
        Some(rest) => match rest.strip_prefix("of ") {
            Some(rest) => rest.split_once(" is ").map(|(all, part)| (part, all))?,
            None => rest.strip_prefix("is ")?.split_once(" of ")?,
        },
        None => [" as a percent of ", " as percent of ", " in percent of ", " is what percent of "]
            .iter()
            .find_map(|between| text.split_once(between))?,
    };
    let number = |text: &str| text.trim().parse::<f64>().ok().filter(|number| number.is_finite() && *number >= 0.0 && *number < 1e15);
    Some((number(part)?, number(all).filter(|all| *all > 0.0)?))
}

/// The number of "square root of 144". Most roots are no fraction.
fn under_a_root(text: &str) -> Option<f64> {
    let text = text.to_lowercase();
    let text = text.strip_prefix("the ").unwrap_or(&text);
    let number = ["square root of ", "sqrt of ", "sqrt ", "root of "].iter().find_map(|lead| text.strip_prefix(lead))?;
    number.parse().ok().filter(|number: &f64| number.is_finite() && *number >= 0.0 && *number < 1e15)
}

/// Sums that start with what to do: the words, what stands between the two numbers,
/// and the sign for that.
const LEADS: &[(&str, &[&str], &str)] = &[
    ("split ", &[" by ", " between ", " among ", " into "], "/"),
    ("divide ", &[" by ", " between "], "/"),
    ("multiply ", &[" by ", " with "], "*"),
    ("add ", &[" and ", " to "], "+"),
    ("subtract ", &[" from "], "-"),
    ("take ", &[" off ", " from ", " away from "], "-"),
    ("tip of ", &[" on "], "of"),
    ("a ", &[" of "], "*"),
    ("the sum of ", &[" and "], "+"),
];

/// "Split 86 by 4" with its sign, "86 / 4". `None` for what starts otherwise.
fn with_its_sign(text: &str) -> Option<String> {
    let text = text.to_lowercase();
    // "240 split three ways" and "90 split between 4".
    let text = match text.split_once(" split ") {
        Some((all, how)) if !all.is_empty() => {
            let how = how.trim_end_matches(" people").trim_start_matches("in ").trim_start_matches("into ");
            match how.ends_with(" ways") || how.starts_with("by ") || how.starts_with("between ") {
                true => format!("split {all} {how}"),
                false => text.clone(),
            }
        }
        _ => text,
    };
    let (_, between, sign) = LEADS.iter().find(|(lead, ..)| text.starts_with(lead))?;
    let rest = LEADS.iter().find_map(|(lead, ..)| text.strip_prefix(lead))?;
    // "Split 90 4 ways".
    let rest = rest.trim_end_matches(" people");
    let rest = rest
        .strip_suffix(" ways")
        .and_then(|rest| rest.rsplit_once(' '))
        .map_or(rest.into(), |(all, ways)| format!("{all} by {ways}"));
    let (one, other) = between.iter().find_map(|word| rest.split_once(word))?;
    // "Subtract 30 from 100" has the numbers the other way round, and "add 20
    // percent to 85" means 20 percent of the 85.
    let is_share = one.ends_with('%') || one.ends_with("percent");
    Some(if *sign == "-" || *sign == "+" && is_share {
        format!("{other} {sign} {one}")
    } else {
        format!("{one} {sign} {other}")
    })
}

fn is_sum(words: &[&str]) -> bool {
    // This is asked for many runs of words, and most start with another word.
    let starts = |word: &str| {
        word.starts_with(|c: char| c.is_ascii_digit() || "(.-\u{2212}".contains(c))
            || spelled(&word.to_lowercase()).is_some()
            || LEADS.iter().any(|(lead, ..)| lead.starts_with(&word.to_lowercase()))
    };
    words.first().is_some_and(|word| starts(word)) && !words.iter().any(|word| is_date_or_size(word)) && worked_out(bare(&words.join(" "))).is_some()
}

/// `2026-12-31`, `1/2/2026`, `12/31/26`, `555-1234` and `1920x1080` have the form
/// of a sum. With spaces in it, it is one.
fn is_date_or_size(word: &str) -> bool {
    let digits = |part: &&str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    let parts = |mark: char| Some(bare(word).split(mark).collect::<Vec<_>>()).filter(|all| all.iter().all(digits));
    let is_date = |mark| parts(mark).is_some_and(|all| matches!(all[..], [first, _, last] if first.len() == 4 || last.len() == 4));
    // The day and the month in either order, and a year of two digits.
    let is_short_date = |mark| {
        let number = |part: &str| part.parse::<u8>().ok().filter(|number| *number > 0);
        let in_year = |one: &str, other: &str| number(one).zip(number(other)).is_some_and(|(a, b)| a.min(b) <= 12 && a.max(b) <= 31);
        parts(mark).is_some_and(|all| matches!(all[..], [one, other, year] if year.len() == 2 && in_year(one, other)))
    };
    let is_phone = parts('-').is_some_and(|all| matches!(all.iter().map(|part| part.len()).collect::<Vec<_>>()[..], [3, 4] | [3, 3, 4]));
    let is_size = |mark| parts(mark).is_some_and(|all| matches!(all[..], [wide, high] if wide.len() > 2 && high.len() > 2));
    ['-', '/'].into_iter().any(|mark| is_date(mark) || is_short_date(mark)) || is_phone || is_size('x')
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Token {
    Number(Ratio),
    Plus,
    Minus,
    Times,
    Over,
    Percent,
    Of,
    /// "30% off 89".
    Off,
    Squared,
    Power,
    Open,
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Fault {
    Zero,
    TooBig,
}

type Result_ = Result<Ratio, Fault>;

/// What a text comes to. `None` if it is no sum: a word that is none of a sum, a
/// number alone, or a sum that stops half way.
fn worked_out(text: &str) -> Option<Result_> {
    if text.len() > LONGEST {
        return None;
    }
    if let Some(text) = with_its_sign(text) {
        return worked_out(&text);
    }
    let tokens = tokens(text)?;
    let joins = |token: &Token| {
        matches!(
            token,
            Token::Plus | Token::Minus | Token::Times | Token::Over | Token::Of | Token::Off | Token::Squared | Token::Power
        )
    };
    let numbers = tokens.iter().filter(|token| matches!(token, Token::Number(_) | Token::Squared)).count();
    if numbers < 2 || !tokens.iter().any(joins) {
        return None;
    }
    let mut reader = Reader { tokens: &tokens, at: 0 };
    let result = reader.sum(0)?;
    (reader.at == tokens.len()).then_some(result)
}

fn tokens(text: &str) -> Option<Vec<Token>> {
    let text = text.to_lowercase();
    let mut out = Vec::new();
    let mut rest = text.as_str();
    // The word before is "twenty" or the like, and a small one may belong to it.
    let mut is_tens = false;
    while let Some(first) = rest.chars().next() {
        let run = |is: &dyn Fn(char) -> bool| rest.find(|c: char| !is(c)).unwrap_or(rest.len());
        let length = if first.is_ascii_digit() || first == '.' {
            let length = run(&|c| c.is_ascii_digit() || c == '.' || c == ',');
            out.push(Token::Number(number(&rest[..length])?));
            length
        } else if first.is_alphabetic() {
            let length = run(&char::is_alphabetic);
            match &rest[..length] {
                "plus" => out.push(Token::Plus),
                "minus" | "less" => out.push(Token::Minus),
                "times" | "x" => out.push(Token::Times),
                "percent" => out.push(Token::Percent),
                "of" => out.push(Token::Of),
                "off" => out.push(Token::Off),
                "squared" => out.push(Token::Squared),
                "cubed" => {
                    out.push(Token::Power);
                    out.push(Token::Number(Ratio { top: 3, bottom: 1 }));
                }
                // "Three quarters of 88".
                part @ ("thirds" | "quarters" | "fifths" | "tenths") if matches!(out.last(), Some(Token::Number(_))) => {
                    out.push(Token::Times);
                    out.push(Token::Number(spelled(part.trim_end_matches('s'))?));
                }
                "dozen" if matches!(out.last(), Some(Token::Number(_))) => {
                    out.push(Token::Times);
                    out.push(Token::Number(Ratio { top: 12, bottom: 1 }));
                }
                // "A 20% tip on 54" is that part of it.
                "tip" | "tax" | "vat" | "fee" | "interest" | "commission" => {
                    // "120 plus 20 percent vat" says what the share is for.
                    if rest[length..].trim().is_empty() && out.last() == Some(&Token::Percent) {
                        rest = "";
                        continue;
                    }
                    rest = rest[length..].strip_prefix(" on ")?;
                    out.push(Token::Of);
                    continue;
                }
                "to" => {
                    out.push(Token::Power);
                    if let Some(more) = rest[length..].strip_prefix(" the power of ") {
                        rest = more;
                        continue;
                    }
                    // "2 to the 8th".
                    let power = rest[length..].strip_prefix(" the ")?.trim_end_matches(" power");
                    let power = ["st", "nd", "rd", "th"].iter().find_map(|end| power.strip_suffix(end))?;
                    out.push(Token::Number(number(power)?));
                    rest = "";
                    continue;
                }
                word @ ("divided" | "multiplied") => {
                    let by = rest[length..].strip_prefix(" by").filter(|rest| !rest.starts_with(char::is_alphabetic))?;
                    out.push(if word == "divided" { Token::Over } else { Token::Times });
                    rest = by;
                    continue;
                }
                word => {
                    let number = spelled(word)?;
                    let small = number.bottom == 1 && (1..10).contains(&number.top);
                    match out.last_mut() {
                        // "Twenty three" is one number.
                        Some(Token::Number(tens)) if small && is_tens => tens.top += number.top,
                        _ => out.push(Token::Number(number)),
                    }
                    is_tens = number.bottom == 1 && (20..100).contains(&number.top) && number.top % 10 == 0;
                    rest = rest[length..].trim_start_matches(' ');
                    // As in "twenty-three", and not in "twenty - three".
                    rest = rest.strip_prefix('-').filter(|rest| is_tens && rest.starts_with(char::is_alphabetic)).unwrap_or(rest);
                    continue;
                }
            }
            length
        } else {
            is_tens = false;
            match first {
                '+' => out.push(Token::Plus),
                '-' | '\u{2212}' | '\u{2013}' => out.push(Token::Minus),
                '*' | '\u{d7}' => out.push(Token::Times),
                '/' | '\u{f7}' => out.push(Token::Over),
                '^' => out.push(Token::Power),
                '%' => out.push(Token::Percent),
                '(' => out.push(Token::Open),
                ')' => out.push(Token::Close),
                ' ' => {}
                _ => return None,
            }
            first.len_utf8()
        };
        rest = &rest[length..];
    }
    Some(out)
}

/// A number in words, and "half".
fn spelled(word: &str) -> Option<Ratio> {
    const TEENS: &[&str] = &["thirteen", "fourteen", "sixteen", "seventeen", "eighteen", "nineteen"];
    const PARTS: &[(&str, i128)] = &[("half", 2), ("third", 3), ("quarter", 4), ("fifth", 5), ("tenth", 10)];
    let teen = TEENS.iter().position(|teen| *teen == word).map(|at| [13, 14, 16, 17, 18, 19][at]);
    let whole = teen.or_else(|| number_word(word)?.parse().ok());
    let part = PARTS.iter().find(|(name, _)| *name == word).map(|(_, bottom)| *bottom);
    whole.map(|top| Ratio { top, bottom: 1 }).or(part.map(|bottom| Ratio { top: 1, bottom }))
}

/// `1,000.5`, `1.5` and `1,5`. Three digits behind a comma are thousands, as in
/// `1,000`. With both marks the last one is for the part below one.
fn number(text: &str) -> Option<Ratio> {
    let in_threes = |whole: &str, mark: char| {
        let mut groups = whole.split(mark);
        let first = groups.next().unwrap_or("");
        (1..=3).contains(&first.len()) && !first.starts_with('0') && groups.all(|group| group.len() == 3)
    };
    let last = text.rfind(['.', ',']).map(|at| (at, text[at..].chars().next().unwrap_or('.')));
    let (whole, part) = match last {
        None => (text.to_string(), ""),
        Some((at, mark)) => {
            let other = if mark == '.' { ',' } else { '.' };
            let (before, after) = (&text[..at], &text[at + 1..]);
            let many = before.contains(mark);
            if (many || mark == ',') && !before.contains(other) && in_threes(text, mark) {
                (text.replace(mark, ""), "")
            } else if many || before.contains(other) && !in_threes(before, other) {
                return None;
            } else {
                (before.replace(other, ""), after)
            }
        }
    };
    let digits = format!("{whole}{part}");
    if digits.is_empty() || digits.len() > DIGITS || last.is_some_and(|(at, _)| at + 1 == text.len()) {
        return None;
    }
    Ratio::new(digits.parse().ok()?, 10i128.pow(part.len() as u32))
}

struct Reader<'a> {
    tokens: &'a [Token],
    at: usize,
}

/// The sides of an operator that may both have gone wrong.
fn both(left: Result_, right: Result_, work: impl Fn(Ratio, Ratio) -> Result_) -> Result_ {
    work(left?, right?)
}

impl Reader<'_> {
    fn next_is(&mut self, token: Token) -> bool {
        let is = self.tokens.get(self.at) == Some(&token);
        self.at += usize::from(is);
        is
    }

    fn sum(&mut self, deep: usize) -> Option<Result_> {
        let mut left = self.product(deep)?;
        loop {
            if let Some(more) = self.share_on_top() {
                left = both(left, Ok(more), Ratio::times);
                continue;
            }
            left = if self.next_is(Token::Plus) {
                both(left, self.product(deep)?, Ratio::plus)
            } else if self.next_is(Token::Minus) {
                both(left, self.product(deep)?, |a, b| a.plus(b.turned()))
            } else {
                return Some(left);
            };
        }
    }

    /// What "plus 19%" and "minus 10%" multiply by. A till and a phone take the
    /// percentage of what stands before it.
    fn share_on_top(&mut self) -> Option<Ratio> {
        let (sign, part) = match self.tokens.get(self.at..self.at + 3)? {
            [sign @ (Token::Plus | Token::Minus), Token::Number(part), Token::Percent] => (sign, *part),
            _ => return None,
        };
        if matches!(self.tokens.get(self.at + 3), Some(Token::Of | Token::Off)) {
            return None;
        }
        let part = part.over(Ratio { top: 100, bottom: 1 }).ok()?;
        let part = if *sign == Token::Plus { part } else { part.turned() };
        self.at += 3;
        part.plus(Ratio { top: 1, bottom: 1 }).ok()
    }

    fn product(&mut self, deep: usize) -> Option<Result_> {
        let mut left = self.one(deep)?;
        loop {
            left = if self.next_is(Token::Times) {
                both(left, self.one(deep)?, Ratio::times)
            } else if self.next_is(Token::Over) {
                both(left, self.one(deep)?, Ratio::over)
            } else if self.next_is(Token::Of) {
                // "Half of 378" and "3/4 of 200".
                both(left, self.one(deep)?, Ratio::times)
            } else {
                return Some(left);
            };
        }
    }

    /// A number, a sum in brackets, or a part of one: "15% of 80". The
    /// percentage in `100 + 10%` is read before this, see `share_on_top`.
    fn one(&mut self, deep: usize) -> Option<Result_> {
        if deep > DEEPEST {
            return None;
        }
        if self.next_is(Token::Minus) {
            return Some(self.one(deep + 1)?.map(Ratio::turned));
        }
        let value = if self.next_is(Token::Open) {
            let inside = self.sum(deep + 1)?;
            if !self.next_is(Token::Close) {
                return None;
            }
            inside
        } else {
            let Some(Token::Number(number)) = self.tokens.get(self.at) else { return None };
            self.at += 1;
            Ok(*number)
        };
        if self.next_is(Token::Squared) {
            return Some(both(value, value, Ratio::times));
        }
        if self.next_is(Token::Power) {
            let Some(Token::Number(power)) = self.tokens.get(self.at) else { return None };
            self.at += 1;
            let times = usize::try_from(power.top).ok().filter(|times| power.bottom == 1 && *times <= 200)?;
            return Some((0..times).try_fold(Ratio { top: 1, bottom: 1 }, |all, _| all.times(value?)));
        }
        if !self.next_is(Token::Percent) {
            return Some(value);
        }
        let is_off = self.next_is(Token::Off);
        if !is_off && !self.next_is(Token::Of) {
            return None;
        }
        let of = self.one(deep + 1)?;
        Some(both(value, of, |part, of| {
            let part = part.times(of)?.over(Ratio { top: 100, bottom: 1 })?;
            if is_off {
                of.plus(part.turned())
            } else {
                Ok(part)
            }
        }))
    }
}

/// `top / bottom`, with nothing left to shorten and `bottom` above zero.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ratio {
    top: i128,
    bottom: i128,
}

impl Ratio {
    fn new(top: i128, bottom: i128) -> Option<Ratio> {
        let (mut a, mut b) = (top.checked_abs()?, bottom.checked_abs()?);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        let by = if bottom < 0 { -a } else { a };
        (by != 0 && bottom != 0).then(|| Ratio {
            top: top / by,
            bottom: bottom / by,
        })
    }

    fn of(top: Option<i128>, bottom: Option<i128>) -> Result_ {
        top.zip(bottom).and_then(|(top, bottom)| Ratio::new(top, bottom)).ok_or(Fault::TooBig)
    }

    fn turned(self) -> Ratio {
        Ratio { top: -self.top, ..self }
    }

    fn plus(self, other: Ratio) -> Result_ {
        let left = self.top.checked_mul(other.bottom);
        let right = other.top.checked_mul(self.bottom);
        let top = left.zip(right).and_then(|(left, right)| left.checked_add(right));
        Ratio::of(top, self.bottom.checked_mul(other.bottom))
    }

    fn times(self, other: Ratio) -> Result_ {
        Ratio::of(self.top.checked_mul(other.top), self.bottom.checked_mul(other.bottom))
    }

    fn over(self, other: Ratio) -> Result_ {
        if other.top == 0 {
            return Err(Fault::Zero);
        }
        Ratio::of(self.top.checked_mul(other.bottom), self.bottom.checked_mul(other.top))
    }

    /// `12`, `0.3`, or `about 3.33333` for one that has no end.
    fn shown(self) -> String {
        const MOST: usize = 10;
        let (whole, mut left) = (self.top.unsigned_abs() / self.bottom.unsigned_abs(), self.top.unsigned_abs() % self.bottom.unsigned_abs());
        let sign = if self.top < 0 { "-" } else { "" };
        let mut digits = String::new();
        // A `left` near the end of the numbers there are is no exact one either.
        while left != 0 && digits.len() < MOST {
            let Some(more) = left.checked_mul(10) else { break };
            digits.push(char::from(b'0' + (more / self.bottom.unsigned_abs()) as u8));
            left = more % self.bottom.unsigned_abs();
        }
        if left == 0 {
            let point = if digits.is_empty() { "" } else { "." };
            return format!("{sign}{whole}{point}{digits}");
        }
        if whole >= 1_000_000 {
            let (bottom, rest) = (self.bottom.unsigned_abs(), self.top.unsigned_abs() % self.bottom.unsigned_abs());
            return format!("about {sign}{}", whole + u128::from(rest >= bottom - rest));
        }
        // Six digits that count, and two behind the point at least.
        let value = self.top.unsigned_abs() as f64 / self.bottom as f64;
        let behind = (5 - value.log10().floor() as i32).clamp(2, 40) as usize;
        let text = format!("{value:.behind$}");
        format!("about {sign}{}", text.trim_end_matches('0').trim_end_matches('.'))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::tests::Kit;
    use crate::cards::Read;
    use crate::reader;

    fn result(text: &str) -> String {
        match worked_out(bare(text)) {
            None => "no".into(),
            Some(Ok(ratio)) => ratio.shown(),
            Some(Err(fault)) => format!("{fault:?}"),
        }
    }

    #[test]
    fn sums_are_worked_out() {
        for (text, wanted) in [
            ("2+2", "4"),
            ("2 + 3 * 4", "14"),
            ("(2 + 3) * 4", "20"),
            ("10 - 4 - 3", "3"),
            ("100 / 5 / 2", "10"),
            ("-5 + 3", "-2"),
            ("3 * -2", "-6"),
            ("-(3 + 4) * 2", "-14"),
            ("15% of 80", "12"),
            ("15 percent of 80", "12"),
            ("10 + 15% of 80", "22"),
            ("15% of (80 + 20) + 1", "16"),
            ("(10 + 5)% of 80", "12"),
            ("50% of 50% of 80", "20"),
            ("12 times 7", "84"),
            ("12 x 7", "84"),
            ("12x7", "84"),
            ("two plus Two", "4"),
            ("99 divided by 3", "33"),
            ("6 multiplied by 7", "42"),
            ("6 \u{d7} 7 \u{2212} 2", "40"),
            ("9 \u{f7} 2", "4.5"),
            ("0.1 + 0.2", "0.3"),
            (".5 + .5", "1"),
            ("1,5 + 1", "2.5"),
            ("1,000 * 2", "2000"),
            ("1,000,000.5 + 0.5", "1000001"),
            ("1.000,5 + 0,5", "1001"),
            ("10 / 3", "about 3.33333"),
            ("2 / 3", "about 0.666667"),
            ("-1 / 3", "about -0.333333"),
            ("1 / 3000000", "about 0.000000333333"),
            ("1000 / 3", "about 333.333"),
            ("10000000 / 3", "about 3333333"),
            ("20000000 / 3", "about 6666667"),
            ("-20000000 / 3", "about -6666667"),
            ("5000000.9 * 1.00000000001", "about 5000001"),
            ("2999999 / 3", "about 999999.67"),
            ("1 / 1024", "0.0009765625"),
            ("1 / 0", "Zero"),
            ("5 / (3 - 3)", "Zero"),
            ("99999999999 * 99999999999", "9999999999800000000001"),
            ("999999999999999999 * 999999999999999999 * 999999999999999999", "TooBig"),
            ("7 * 6 = ?", "42"),
            ("half of 378", "189"),
            ("3/4 of 200", "150"),
            ("a quarter of 20", "5"),
            ("100 + 10%", "110"),
            ("80 minus 25 percent", "60"),
            ("3 to the power of 4", "81"),
            ("2^10 - 1", "1023"),
            ("19 percent tax on 200", "38"),
            ("split 90 by 4", "22.5"),
            ("split 90 3 ways", "30"),
            ("add 340 and 89", "429"),
            ("a third of 90", "30"),
            ("add 20 percent to 85", "102"),
            ("subtract 15% from 200", "170"),
            ("subtract 30 from 100", "70"),
            ("take 20% off 85", "68"),
            ("tip of 18% on 50", "9"),
            ("12 dozen", "144"),
            ("9 cubed", "729"),
            ("split 60 between 3 people", "20"),
            ("250 less 30 percent", "175"),
            ("three quarters of 88", "66"),
            ("two thirds of 90", "60"),
            ("1/8 as a decimal", "0.125"),
            ("2 to the 8th", "256"),
            ("2 to the 8th power", "256"),
            ("quarter of 20", "5"),
            ("30 percent off 89", "62.3"),
            ("30% off 89 + 1", "63.3"),
            ("20% tip on 54.50", "10.9"),
            ("5 squared", "25"),
            ("2 * 5 squared", "50"),
            ("nineteen plus twenty three", "42"),
            ("twenty-three plus one", "24"),
            ("twenty - three", "17"),
            ("twenty 3 plus 1", "no"),
            ("half past 7", "no"),
            ("tip on 20", "no"),
            ("20 off 30", "no"),
        ] {
            assert_eq!(result(text), wanted, "{text}");
        }
    }

    #[test]
    fn what_is_no_sum_is_left_alone() {
        for text in [
            "",
            "5",
            "-5",
            "(5)",
            "5%",
            "15% of",
            "3 +",
            "* 3",
            "3 4",
            "3 + + 4 5",
            "(3 + 4",
            "3 + 4)",
            "()",
            "3 kg + 4 kg",
            "$5 + $3",
            "4.6.2 + 1",
            "1,00,0 + 1",
            "10.0.0.1/8",
            "1e5 + 1",
            "the capital of France",
            "half of it",
            "3 divided 4",
            "3 divided bye 4",
            "1234567890123456789 + 1",
        ] {
            assert_eq!(result(text), "no", "{text}");
        }
        let deep = format!("{}1 + 1{}", "(".repeat(90), ")".repeat(90));
        assert_eq!(result(&deep), "no");
        for words in [
            &["2026-12-31"][..],
            &["1/2/2026"],
            &["31/12/2026?"],
            &["12/31/26"],
            &["31-12-26"],
            &["555-1234"],
            &["555-123-4567"],
            &["1920x1080"],
            &["of", "80"],
            &["what", "is", "3+4"],
        ] {
            assert!(matches!(sum(words), Took::No), "{words:?}");
        }
        assert!(matches!(sum(&["2026", "-", "12", "-", "31"]), Took::Yes(value) if value.id == "2026 - 12 - 31"));
        for words in ["100/5/2", "99/12/10", "1000-250", "100-25"] {
            assert!(matches!(sum(&[words]), Took::Yes(_)), "{words}");
        }
    }

    #[test]
    fn brackets_stay_only_in_a_sum() {
        for yes in ["(3 + 4) * 2", "what is (3 + 4) * 2?", "15% of (80 + 20) please", "2*(3+4)"] {
            assert!(has_brackets(yes), "{yes}");
        }
        for no in [
            "3 + 4",
            "turn off wifi (now)",
            "move it to workspace 3 (the second one)",
            "volume 40 (or 50)",
            "(remind me in 5 minutes)",
        ] {
            assert!(!has_brackets(no), "{no}");
        }
    }

    #[test]
    fn a_part_is_told_in_percent() {
        for text in ["40 as a percent of 250", "percent is 40 of 250", "percent of 250 is 40", "40 is what percent of 250"] {
            assert_eq!(answer(text).as_deref(), Some("40 is 16 percent of 250."), "{text}");
        }
        assert_eq!((share("percent of 0 is 4"), share("percent is the battery of 5")), (None, None));
    }

    #[test]
    fn what_a_share_is_for_changes_nothing() {
        assert_eq!(worked_out("120 plus 20 percent vat"), worked_out("120 plus 20 percent"));
        assert!(worked_out("120 plus 20 percent vat").is_some());
    }

    /// "In 3 hours" is a time as well, and here it is none.
    #[test]
    fn minutes_in_three_hours_are_a_sum() {
        let kit = Kit::new();
        for text in [
            "how many minutes in 3 hours",
            "how many days in a year",
            "what percent is 30 of 120",
            "what is 40 as a percent of 250",
            "how many weeks are in a year",
        ] {
            let Read::One(reading) = reader::read(text, &kit.here()) else { panic!("{text}") };
            assert_eq!(reading.card.unwrap().id, "ask.sum", "{text}");
        }
    }

    #[test]
    fn a_sum_is_read_from_end_to_end() {
        let kit = Kit::new();
        for (request, wanted) in [
            ("what is 15% of 80", "15% of 80 is 12."),
            ("What's 15% of 80?", "15% of 80 is 12."),
            ("what is (3 + 4) * 2?", "(3 + 4) * 2 is 14."),
            ("please calculate (3 + 4) * 2 please", "(3 + 4) * 2 is 14."),
            ("how much is 99 divided by 3", "99 divided by 3 is 33."),
            ("12 * 7 =", "12 * 7 is 84."),
            ("1/0", "Nothing can be divided by zero."),
        ] {
            let Read::One(reading) = reader::read(request, &kit.here()) else { panic!("{request}") };
            assert_eq!(reading.card.unwrap().id, "ask.sum", "{request}");
            assert_eq!(answer(&reading.values[0].id).as_deref(), Some(wanted), "{request}");
        }
        for request in [
            "what is the capital of france",
            "what is 15% of my battery",
            "12 * 7 apples",
            "how much is 5",
            "what's on 2026-12-31",
        ] {
            assert_eq!(reader::read(request, &kit.here()), Read::No, "{request}");
        }
        assert_eq!(answer("rm -rf"), None);
    }
}
