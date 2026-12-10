//! What a reply may copy out of the request.
//!
//! A small model garbles names it has never seen: `pavucontrol` came back as
//! `pavu`, and `ubuntuforums.org` as `ubentufim.org`. So an app name, a
//! typed-out URL and the name of a picture are not left to the model's
//! spelling. The grammar offers the request's own words and nothing else, and
//! the model only picks one.
//!
//! `train/hints.py` does the same and `tests/fixtures/hints.json` pins the two
//! together, because the training data is filtered with the Python side.

use crate::action::{Action, BindTarget};

/// Commands whose name is not what people call the app. The model has seen
/// these, and they are the only app names it may write from memory.
pub const ALIASES: &[&str] = &["code", "element-desktop", "ghb", "hx", "nvim", "telegram-desktop", "xournalpp"];

const EDGE: &str = "\"'`.,;:!?()[]{}<>";
/// What gets trimmed off a file name or path. Dots and colons stay, except
/// at the very end, where they are the sentence's.
const MEDIA_EDGE: &str = "\"'`()[]{}<>,;!?";
const MAX_WORDS: usize = 60;
const MAX_URL: usize = 190;
const MAX_MEDIA: usize = 120;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hints {
    /// Lowercase words of the request, in order.
    words: Vec<String>,
    /// Names an app or terminal program may take.
    pub ids: Vec<String>,
    /// URLs typed out in the request, with `https://` in front.
    pub urls: Vec<String>,
    /// What a background may be called: every run of one to three words, as
    /// typed, so `~/Pictures/wall.png` and `Tokyo Sunset` are both here.
    pub media: Vec<String>,
    /// The request's words exactly as typed. Free text, such as a reminder's
    /// message, is a run of these.
    pub typed: Vec<String>,
}

/// A word without the punctuation in front of it.
pub fn open_edge(token: &str) -> &str {
    token.trim_start_matches(|c| MEDIA_EDGE.contains(c))
}

/// A word without the punctuation that closes it or its sentence.
pub fn close_edge(token: &str) -> &str {
    token.trim_end_matches(|c| MEDIA_EDGE.contains(c) || c == '.' || c == ':')
}

fn push(list: &mut Vec<String>, item: String) {
    if !list.contains(&item) {
        list.push(item);
    }
}

fn is_id(word: &str) -> bool {
    let mut chars = word.chars();
    let first = match chars.next() {
        Some(c) => c,
        None => return false,
    };
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '_';
    word.len() <= 64 && plain(first) && chars.all(|c| plain(c) || c == '-')
}

fn is_url_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || "._~:/?#@!$&()*+,;=%-".contains(c)
}

/// `Example.com/Path` becomes `https://example.com/Path`. Anything that is
/// not a host name with a dot and a letters-only ending is not a URL.
fn url(token: &str) -> Option<String> {
    let lower = token.to_ascii_lowercase();
    let start = if lower.starts_with("https://") {
        8
    } else if lower.starts_with("http://") {
        7
    } else {
        0
    };
    let rest = &token[start..];
    let cut = rest.find(|c| c == '/' || c == '?' || c == '#').unwrap_or(rest.len());
    let (host, tail) = rest.split_at(cut);
    let host = host.to_ascii_lowercase();
    let labels: Vec<&str> = host.split('.').collect();
    let label_ok = |l: &&str| !l.is_empty() && l.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    let ending = labels.last()?;
    if labels.len() < 2 || !labels.iter().all(label_ok) || ending.len() < 2 || !ending.chars().all(|c| c.is_ascii_lowercase()) {
        return None;
    }
    if !tail.chars().all(is_url_char) {
        return None;
    }
    let out = format!("https://{host}{tail}");
    (out.len() <= MAX_URL).then_some(out)
}

impl Hints {
    pub fn from_request(request: &str) -> Hints {
        let mut hints = Hints::default();
        for token in request.split_whitespace().take(MAX_WORDS) {
            let token = token.trim_matches(|c| EDGE.contains(c));
            if let Some(found) = url(token) {
                // An all-caps request means the same address in lowercase.
                let lowered = found.to_ascii_lowercase();
                push(&mut hints.urls, found);
                push(&mut hints.urls, lowered);
            }
            let mut word = token.to_ascii_lowercase();
            if word.ends_with("'s") {
                word.truncate(word.len() - 2);
            }
            hints.words.push(word);
        }
        for (i, word) in hints.words.iter().enumerate() {
            if is_id(word) {
                push(&mut hints.ids, word.clone());
            }
            // "lazy docker" and "obs studio" name one program in two words.
            if let Some(next) = hints.words.get(i + 1) {
                for joined in [format!("{word}{next}"), format!("{word}-{next}")] {
                    if is_id(&joined) {
                        push(&mut hints.ids, joined);
                    }
                }
            }
        }
        for alias in ALIASES {
            push(&mut hints.ids, alias.to_string());
        }
        hints.typed = request.split_whitespace().take(MAX_WORDS).map(str::to_string).collect();
        let typed: Vec<&str> = hints.typed.iter().map(|token| close_edge(open_edge(token))).filter(|token| !token.is_empty()).collect();
        for start in 0..typed.len() {
            for len in 1..=3.min(typed.len() - start) {
                let span = typed[start..start + len].join(" ");
                if span.chars().count() <= MAX_MEDIA && !span.starts_with('-') {
                    push(&mut hints.media, span);
                }
            }
        }
        hints
    }

    /// True when `text` is a run of the request's words as typed. Punctuation
    /// may be dropped in front of the first word and after the last.
    pub fn copies(&self, text: &str) -> bool {
        let wanted: Vec<&str> = text.split(' ').collect();
        let last = wanted.len() - 1;
        (0..self.typed.len()).any(|start| {
            start + wanted.len() <= self.typed.len()
                && wanted.iter().enumerate().all(|(i, word)| {
                    let mut typed = self.typed[start + i].as_str();
                    if i == 0 {
                        typed = open_edge(typed);
                    }
                    if i == last {
                        typed = close_edge(typed);
                    }
                    !word.is_empty() && typed == *word
                })
        })
    }

    /// True when each word of `label` is a word of the request.
    fn said(&self, label: &str) -> bool {
        label.split_whitespace().all(|w| {
            let w = w.trim_matches(|c| EDGE.contains(c)).to_ascii_lowercase();
            self.words.contains(&w)
        })
    }

    /// Replaces a label the model made up. The label is free text and comes
    /// before the target in the reply, so the grammar cannot hold it to the
    /// request. If the target was copied from the request and the label was
    /// not, the label becomes the target's own name.
    pub fn tidy(&self, action: Action) -> Action {
        let Action::Bind { keys, label, target } = action else {
            return action;
        };
        let name = match &target {
            BindTarget::Launch(id) if !ALIASES.contains(&id.as_str()) => Some(capital(id)),
            BindTarget::Tui(id) if !ALIASES.contains(&id.as_str()) => Some(id.clone()),
            BindTarget::Webapp(link) if self.urls.contains(link) => site(link).map(|s| capital(&s)),
            _ => None,
        };
        let label = match name {
            Some(name) if !self.said(&label) && !same(&label, &name) => name,
            _ => label,
        };
        Action::Bind { keys, label, target }
    }
}

fn same(a: &str, b: &str) -> bool {
    let key = |s: &str| s.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect::<String>();
    key(a) == key(b)
}

fn capital(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

/// The name part of a host: `acme` in `https://app.acme.io/board`.
fn site(link: &str) -> Option<String> {
    let host = link.strip_prefix("https://")?;
    let host = &host[..host.find(|c| c == '/' || c == '?' || c == '#').unwrap_or(host.len())];
    let labels: Vec<&str> = host.split('.').collect();
    let n = labels.len();
    if n < 2 {
        return None;
    }
    let second_level = ["co", "com", "org", "net", "ac", "gov", "edu"];
    let at = if n >= 3 && second_level.contains(&labels[n - 2]) { n - 3 } else { n - 2 };
    Some(labels[at].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Deserialize)]
    struct Fixture {
        aliases: Vec<String>,
        cases: Vec<Case>,
    }

    #[derive(serde::Deserialize)]
    struct Case {
        request: String,
        ids: Vec<String>,
        urls: Vec<String>,
        media: Vec<String>,
        #[serde(default)]
        copies: Vec<String>,
        #[serde(default)]
        not_copies: Vec<String>,
    }

    #[test]
    fn matches_the_python_side() {
        let fixture: Fixture = serde_json::from_str(include_str!("../tests/fixtures/hints.json")).unwrap();
        assert_eq!(fixture.aliases, ALIASES);
        for case in fixture.cases {
            let hints = Hints::from_request(&case.request);
            assert_eq!(hints.ids, case.ids, "{}", case.request);
            assert_eq!(hints.urls, case.urls, "{}", case.request);
            assert_eq!(hints.media, case.media, "{}", case.request);
            for text in &case.copies {
                assert!(hints.copies(text), "{}: {text}", case.request);
            }
            for text in &case.not_copies {
                assert!(!hints.copies(text), "{}: {text}", case.request);
            }
        }
    }

    fn bind(label: &str, target: BindTarget) -> Action {
        Action::Bind {
            keys: "SUPER + P".into(),
            label: label.into(),
            target,
        }
    }

    fn label_of(action: Action) -> String {
        match action {
            Action::Bind { label, .. } => label,
            _ => panic!("not a bind"),
        }
    }

    #[test]
    fn a_made_up_label_becomes_the_program_name() {
        let hints = Hints::from_request("bind super+shift+p to pavucontrol");
        let fixed = hints.tidy(bind("Pavu", BindTarget::Launch("pavucontrol".into())));
        assert_eq!(label_of(fixed), "Pavucontrol");
        let fixed = hints.tidy(bind("Pavu", BindTarget::Tui("pavucontrol".into())));
        assert_eq!(label_of(fixed), "pavucontrol");
    }

    #[test]
    fn a_label_from_the_request_stays() {
        let hints = Hints::from_request("super g opens gimp");
        assert_eq!(label_of(hints.tidy(bind("GIMP", BindTarget::Launch("gimp".into())))), "GIMP");
        let hints = Hints::from_request("super o for obs studio");
        assert_eq!(label_of(hints.tidy(bind("OBS Studio", BindTarget::Launch("obs".into())))), "OBS Studio");
    }

    #[test]
    fn a_known_name_keeps_the_models_label() {
        let hints = Hints::from_request("super c opens vscode");
        assert_eq!(label_of(hints.tidy(bind("VS Code", BindTarget::Launch("code".into())))), "VS Code");
        let hints = Hints::from_request("super y opens youtube");
        let action = bind("YouTube", BindTarget::Webapp("https://youtube.com".into()));
        assert_eq!(label_of(hints.tidy(action)), "YouTube");
    }

    #[test]
    fn a_typed_url_gets_its_site_name() {
        let hints = Hints::from_request("super shift u should open https://ubuntuforums.org as a web app");
        let link = BindTarget::Webapp("https://ubuntuforums.org".into());
        assert_eq!(label_of(hints.tidy(bind("Bubentufim", link.clone()))), "Ubuntuforums");
        assert_eq!(label_of(hints.tidy(bind("Ubuntuforums", link))), "Ubuntuforums");
        assert_eq!(site("https://app.acme.io/board").as_deref(), Some("acme"));
        assert_eq!(site("https://news.bbc.co.uk").as_deref(), Some("bbc"));
    }

    #[test]
    fn a_background_can_be_a_path_or_a_few_words() {
        let hints = Hints::from_request("Change the desktop background to \"Tokyo Sunset\".");
        for name in ["Tokyo Sunset", "Sunset", "background to Tokyo"] {
            assert!(hints.media.contains(&name.to_string()), "{name}: {:?}", hints.media);
        }
        let hints = Hints::from_request("use ~/Pictures/wall.png, please");
        assert!(hints.media.contains(&"~/Pictures/wall.png".to_string()), "{:?}", hints.media);
        assert!(!Hints::from_request("-rf now").media.contains(&"-rf".to_string()));
    }

    #[test]
    fn other_actions_pass_through() {
        let hints = Hints::from_request("nord");
        let action = Action::Cmd {
            argv: vec!["theme".into(), "set".into(), "nord".into()],
        };
        assert_eq!(hints.tidy(action.clone()), action);
    }
}
