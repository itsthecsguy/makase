//! Commands a newer Omarchy renamed.
//!
//! The model, the rules and saved plans keep the names Makase was trained on.
//! When this Omarchy hides an old name and has the new one, the old words turn
//! into the new ones only where a command runs, is shown in a plan or is
//! written into a keybinding. An Omarchy that still has the old name runs it
//! as before.

#[derive(Debug)]
pub struct Rename {
    pub old: &'static [&'static str],
    pub new: &'static [&'static str],
    /// Values that changed with the name, old first. A value not listed stays
    /// as it is.
    pub values: &'static [(&'static str, &'static str)],
}

pub const RENAMES: &[Rename] = &[
    // Omarchy 4.6 moved these switches to `omarchy device`.
    Rename {
        old: &["toggle", "touchpad"],
        new: &["device", "touchpad"],
        values: &[],
    },
    Rename {
        old: &["toggle", "touchscreen"],
        new: &["device", "touchscreen"],
        values: &[],
    },
    // It turned the dock's auto-hide switch into a visibility setting, and
    // reads an old `autohide` as `hidden` when on and `first-app` when off.
    Rename {
        old: &["dock", "autohide"],
        new: &["dock", "visibility"],
        values: &[("on", "hidden"), ("off", "first-app")],
    },
    // And it calls the file manager launcher `files`.
    Rename {
        old: &["launch", "nautilus"],
        new: &["launch", "files"],
        values: &[],
    },
];

fn starts_with<S: AsRef<str>>(argv: &[S], prefix: &[&str]) -> bool {
    argv.len() >= prefix.len() && prefix.iter().zip(argv).all(|(p, a)| *p == a.as_ref())
}

impl Rename {
    pub fn applies_to<S: AsRef<str>>(&self, argv: &[S]) -> bool {
        starts_with(argv, self.old)
    }

    /// `argv` in the new words. A command this rename is not about comes back
    /// as it is.
    pub fn to_new(&self, argv: &[String]) -> Vec<String> {
        if !self.applies_to(argv) {
            return argv.to_vec();
        }
        let mut out: Vec<String> = self.new.iter().map(|w| w.to_string()).collect();
        let mut rest = argv[self.old.len()..].iter();
        if let Some(value) = rest.next() {
            let renamed = self.values.iter().find(|(old, _)| old == value).map(|(_, new)| *new);
            out.push(renamed.unwrap_or(value).to_string());
        }
        out.extend(rest.cloned());
        out
    }

    /// The old word for a value the new command printed, or `None` when the
    /// old command had no such value.
    pub fn old_value<'a>(&self, value: &'a str) -> Option<&'a str> {
        if self.values.is_empty() {
            return Some(value);
        }
        self.values.iter().find(|(_, new)| *new == value).map(|(old, _)| *old)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    fn rename(old: &str) -> &'static Rename {
        RENAMES.iter().find(|r| r.old.join(" ") == old).unwrap()
    }

    #[test]
    fn renames_the_words_and_keeps_plain_values() {
        assert_eq!(rename("toggle touchpad").to_new(&argv("toggle touchpad off")), argv("device touchpad off"));
        assert_eq!(rename("launch nautilus").to_new(&argv("launch nautilus")), argv("launch files"));
    }

    #[test]
    fn renames_values_that_changed() {
        let dock = rename("dock autohide");
        assert_eq!(dock.to_new(&argv("dock autohide on")), argv("dock visibility hidden"));
        assert_eq!(dock.to_new(&argv("dock autohide off")), argv("dock visibility first-app"));
        assert_eq!(dock.old_value("hidden"), Some("on"));
        assert_eq!(dock.old_value("first-app"), Some("off"));
        // The old switch had no word for these.
        assert_eq!(dock.old_value("always"), None);
        assert_eq!(dock.old_value("off"), None);
    }

    #[test]
    fn leaves_other_commands_alone() {
        assert_eq!(rename("toggle touchpad").to_new(&argv("toggle animations off")), argv("toggle animations off"));
        assert_eq!(rename("dock autohide").to_new(&argv("dock position left")), argv("dock position left"));
    }
}
