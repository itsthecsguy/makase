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

/// Programs the training data knows as terminal programs, by the command that
/// starts them: `TUIS` and `MORE_TUIS` in `train/spec.py`. A training row binds
/// a key to a terminal program only for one of these, or when the request has
/// a word for a terminal in it. `Hints::tidy` holds a reply to the same rule.
pub const TUIS: &[&str] = &[
    "btop",
    "htop",
    "lazygit",
    "lazydocker",
    "nvim",
    "yazi",
    "ranger",
    "ncdu",
    "cliamp",
    "impala",
    "bluetui",
    "wiremix",
    "k9s",
    "neomutt",
    "newsboat",
    "cmus",
    "ncspot",
    "tmux",
    "vim",
    "hx",
    "nvtop",
    "gdu",
    "tig",
    "calcurse",
    "weechat",
    "irssi",
    "aerc",
    "lf",
    "nnn",
    "glances",
    "opencode",
    "btm",
    "gotop",
    "zenith",
    "ctop",
    "dive",
    "lazysql",
    "lazynpm",
    "gitui",
    "mc",
    "vifm",
    "broot",
    "xplr",
    "joshuto",
    "ncmpcpp",
    "mocp",
    "musikcube",
    "termusic",
    "cava",
    "cmatrix",
    "fastfetch",
    "bluetuith",
    "nmtui",
    "pulsemixer",
    "alsamixer",
    "ncpamixer",
    "bandwhich",
    "nethogs",
    "iftop",
    "bmon",
    "mtr",
    "gping",
    "termshark",
    "kdash",
    "oxker",
    "taskell",
    "calcure",
    "khal",
    "wordgrinder",
    "micro",
    "nano",
    "kak",
    "amp",
    "mutt",
    "alpine",
    "meli",
    "tut",
    "gomuks",
    "iamb",
    "senpai",
    "profanity",
    "discordo",
    "nchat",
    "w3m",
    "lynx",
    "browsh",
    "elinks",
    "newsraft",
    "nom",
    "tuir",
    "cointop",
    "ticker",
    "tickrs",
    "mop",
    "sampler",
    "powertop",
    "iotop",
    "atop",
    "nmon",
    "bashtop",
    "dua",
    "diskonaut",
    "clifm",
    "visidata",
    "lazyjj",
    "jjui",
    "harlequin",
    "pgcli",
    "mycli",
    "litecli",
    "iredis",
    "posting",
    "atac",
    "slumber",
    "scli",
    "toot",
    "jrnl",
    "nb",
    "pass",
    "gopass",
    "hledger-ui",
    "tmuxp",
    "byobu",
    "screen",
    "emacsclient",
    "crush",
    "codex",
    "aider",
];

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
    pub words: Vec<String>,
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
/// not a host name with a dot and a letters-only ending is not a URL, unless
/// it starts with `https://`. Then it may be a number or one word, and have
/// a port.
pub fn url(token: &str) -> Option<String> {
    let lower = token.to_ascii_lowercase();
    let start = if lower.starts_with("https://") {
        8
    } else if lower.starts_with("http://") {
        7
    } else {
        0
    };
    let rest = &token[start..];
    let cut = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, tail) = rest.split_at(cut);
    let host = host.to_ascii_lowercase();
    let label_ok = |l: &str| !l.is_empty() && l.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if start == 8 {
        let (name, port) = host.split_once(':').unwrap_or((&host, "443"));
        let port_ok = (1..=5).contains(&port.len()) && port.bytes().all(|b| b.is_ascii_digit());
        if !port_ok || !name.split('.').all(label_ok) {
            return None;
        }
    } else {
        let (name, ending) = host.rsplit_once('.')?;
        if !name.split('.').all(label_ok) || ending.len() < 2 || !ending.chars().all(|c| c.is_ascii_lowercase()) {
            return None;
        }
    }
    if !tail.chars().all(is_url_char) {
        return None;
    }
    let out = format!("https://{host}{tail}");
    (out.len() <= MAX_URL).then_some(out)
}

/// True for an address that `https://` would not reach as it stands, most
/// often a machine at home: `http://nas:8080`, `localhost:3000`.
pub fn is_plain_http(word: &str) -> bool {
    let word = word.trim_matches(|c| EDGE.contains(c)).to_ascii_lowercase();
    if word.starts_with("http://") {
        return url(&word).is_none();
    }
    let host = word.split(['/', '?', '#']).next().unwrap_or("");
    let named = host
        .split_once(':')
        .is_some_and(|(name, port)| (name.contains('.') || name == "localhost") && port.len() > 1);
    named && url(&format!("https://{host}")).is_some()
}

impl Hints {
    /// Whether the request has a word for a terminal in it. The training
    /// rows call a program a terminal program only when it has, by the same
    /// test, in `train/union.py`.
    pub fn says_terminal(&self) -> bool {
        let marks = ["termin", "tui", "console", "shell"];
        let line = self.words.iter().any(|word| word == "command-line" || word == "commandline");
        let pair = self.words.windows(2).any(|pair| pair[0] == "command" && pair[1] == "line");
        line || pair || self.words.iter().any(|word| word.ends_with("cli") || marks.iter().any(|mark| word.contains(mark)))
    }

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
    ///
    /// A program is a desktop app unless the request has a word for a
    /// terminal or the training data knows the program as a terminal one.
    /// The model was taught that and still guessed on names it had never
    /// seen: `sntop` came back as a terminal program from seven fine-tunes
    /// of nine. The grammar cannot settle it, because with the terminal kind
    /// held back the model's next pick was a window action. So the rule is
    /// applied here.
    pub fn tidy(&self, action: Action) -> Action {
        let Action::Bind { keys, label, target } = action else {
            return action;
        };
        let (label, target) = match target {
            BindTarget::Tui(id) if !TUIS.contains(&id.as_str()) && !self.says_terminal() => {
                let label = if same(&label, &id) { capital(&id) } else { label };
                (label, BindTarget::Launch(id))
            }
            target => (label, target),
        };
        let name = match &target {
            BindTarget::Launch(id) if !ALIASES.contains(&id.as_str()) => Some(capital(id)),
            BindTarget::Tui(id) if !ALIASES.contains(&id.as_str()) => Some(id.clone()),
            // `192.168.1.1` has no name in it.
            BindTarget::Webapp(link) if self.urls.contains(link) => site(link).map(|s| if s.parse::<u8>().is_ok() { host(link).unwrap_or(link).to_string() } else { capital(&s) }),
            _ => None,
        };
        let label = match name {
            Some(name) if !self.said(&label) && !same(&label, &name) => name,
            _ => label,
        };
        Action::Bind { keys, label, target }
    }
}

/// True when two names differ only in case, spaces and punctuation.
pub fn same(a: &str, b: &str) -> bool {
    let key = |s: &str| s.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect::<String>();
    key(a) == key(b)
}

pub fn capital(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

/// `app.acme.io` in `https://app.acme.io/board`.
fn host(link: &str) -> Option<&str> {
    link.strip_prefix("https://")?.split(['/', '?', '#']).next()
}

/// The name part of a host: `acme` in `https://app.acme.io/board`.
pub fn site(link: &str) -> Option<String> {
    let host = host(link)?;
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
        tuis: Vec<String>,
        cases: Vec<Case>,
    }

    #[derive(serde::Deserialize)]
    struct Case {
        request: String,
        ids: Vec<String>,
        urls: Vec<String>,
        media: Vec<String>,
        #[serde(default)]
        terminal: bool,
        #[serde(default)]
        copies: Vec<String>,
        #[serde(default)]
        not_copies: Vec<String>,
    }

    #[test]
    fn matches_the_python_side() {
        let fixture: Fixture = serde_json::from_str(include_str!("../tests/fixtures/hints.json")).unwrap();
        assert_eq!(fixture.aliases, ALIASES);
        assert_eq!(fixture.tuis, TUIS);
        for case in fixture.cases {
            let hints = Hints::from_request(&case.request);
            assert_eq!(hints.says_terminal(), case.terminal, "{}", case.request);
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
    fn a_word_for_a_terminal_is_found_as_the_training_rows_find_it() {
        for request in [
            "super c opens claude in a terminal",
            "bind super+c to the claude cli",
            "super g opens the gemini tui",
            "open claude in the Terminal with super c",
            "super c runs claude on the command line",
            "super c runs claude from a shell",
            "super c: claude, console",
        ] {
            assert!(Hints::from_request(request).says_terminal(), "{request}");
        }
        for request in ["super c opens claude", "bind super+k to kagi", "super+shift+l opens linear", "click to focus", ""] {
            assert!(!Hints::from_request(request).says_terminal(), "{request}");
        }
    }

    #[test]
    fn a_program_is_a_desktop_app_until_the_request_or_the_table_says_terminal() {
        let tui = |id: &str, label: &str| bind(label, BindTarget::Tui(id.into()));
        let launch = |id: &str, label: &str| bind(label, BindTarget::Launch(id.into()));
        // A name nobody has heard of, and no word for a terminal.
        let hints = Hints::from_request("bind super+shift+g to sntop");
        assert_eq!(hints.tidy(tui("sntop", "sntop")), launch("sntop", "Sntop"));
        assert_eq!(hints.tidy(tui("sntop", "Monitor")), launch("sntop", "Sntop"));
        assert_eq!(hints.tidy(launch("sntop", "Sntop")), launch("sntop", "Sntop"));
        // A label out of the request is kept as typed.
        let hints = Hints::from_request("super g opens my Top thing sntop");
        assert_eq!(hints.tidy(tui("sntop", "Top thing")), launch("sntop", "Top thing"));
        // The request says where it runs.
        for request in ["bind super+shift+g to sntop in a terminal", "super g: sntop, the cli", "open sntop in a shell with super g"] {
            let hints = Hints::from_request(request);
            assert_eq!(hints.tidy(tui("sntop", "sntop")), tui("sntop", "sntop"), "{request}");
        }
        // The training data knows these as terminal programs.
        for (request, id, label) in [
            ("bind super+b to btop", "btop", "btop"),
            ("super n opens neovim", "nvim", "Neovim"),
            ("super h for helix", "hx", "Helix"),
        ] {
            let hints = Hints::from_request(request);
            assert_eq!(hints.tidy(tui(id, label)), tui(id, label), "{request}");
        }
        // Nothing else of a reply is touched.
        let hints = Hints::from_request("bind super+shift+g to sntop");
        let site = bind("Sntop", BindTarget::Webapp("https://sntop.com".into()));
        assert_eq!(hints.tidy(site.clone()), site);
    }

    #[test]
    fn a_made_up_label_becomes_the_program_name() {
        let hints = Hints::from_request("bind super+shift+p to pavucontrol");
        let fixed = hints.tidy(bind("Pavu", BindTarget::Launch("pavucontrol".into())));
        assert_eq!(label_of(fixed), "Pavucontrol");
        let hints = Hints::from_request("bind super+shift+p to pavucontrol in a terminal");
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
