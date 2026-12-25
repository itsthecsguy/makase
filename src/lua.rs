//! Just enough of Lua to add a line to a file someone else wrote.
//!
//! Omarchy's Hyprland config is Lua, and a line cannot go just anywhere. A
//! `return` ends its block, so a line put after a file's last `return` stops
//! the whole file from loading. The user's shortcuts and settings go with it.
//!
//! This reads strings, comments and the words that open and close a block,
//! and nothing else. When it cannot follow a file to its end, it says so and
//! the file is left alone.

use crate::system::{words, System};
use std::path::Path;

/// Where in `text` a new line may go: a byte offset at the start of a line,
/// or right in front of a `return` that shares its line. `None` when a string, a
/// comment or a block is still open at the end, which is a file Lua would
/// not load.
pub fn room_for_a_line(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    // Some editors put this mark at the start of a file, and Lua skips it.
    let first = if text.starts_with('\u{feff}') { '\u{feff}'.len_utf8() } else { 0 };
    let mut at = first;
    // Open blocks and brackets.
    let mut depth = 0usize;
    let mut last_return = None;
    // Lua skips a first line that starts with `#`.
    if bytes.get(first) == Some(&b'#') {
        at = line_end(bytes, first);
    }
    while let Some(&byte) = bytes.get(at) {
        match byte {
            b'-' if bytes.get(at + 1) == Some(&b'-') => {
                at = match long_bracket(bytes, at + 2) {
                    Some(level) => close_of(bytes, at + 2, level)?,
                    None => line_end(bytes, at),
                };
            }
            b'[' if long_bracket(bytes, at).is_some() => at = close_of(bytes, at, long_bracket(bytes, at)?)?,
            b'"' | b'\'' => at = string_end(bytes, at)?,
            b'(' | b'{' | b'[' => {
                depth += 1;
                at += 1;
            }
            b')' | b'}' | b']' => {
                depth = depth.checked_sub(1)?;
                at += 1;
            }
            b'0'..=b'9' => at = word_end(bytes, at),
            _ if is_word(byte) => {
                let end = word_end(bytes, at);
                match &text[at..end] {
                    // `for` and `while` have a `do` of their own.
                    "function" | "if" | "do" | "repeat" => depth += 1,
                    "end" | "until" => depth = depth.checked_sub(1)?,
                    // Lua ends a file at its `return`. A second one is an error.
                    "return" if depth == 0 && last_return.is_some() => return None,
                    "return" if depth == 0 => last_return = Some(at),
                    _ => {}
                }
                at = end;
            }
            _ => at += 1,
        }
    }
    if depth > 0 {
        return None;
    }
    let Some(at) = last_return else { return Some(text.len()) };
    // With nothing but space in front of it, the whole line moves down.
    let start = text[..at].rfind('\n').map_or(first, |newline| newline + 1);
    Some(if text[start..at].trim().is_empty() { start } else { at })
}

/// `text` without its comments, with every line still at its own number. Of a
/// file that cannot be followed to its end, it is the part up to there.
pub fn without_comments(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::new();
    let (mut at, mut kept) = (0, 0);
    while let Some(&byte) = bytes.get(at) {
        let end = match byte {
            b'-' if bytes.get(at + 1) == Some(&b'-') => {
                out.push_str(&text[kept..at]);
                kept = at;
                let end = match long_bracket(bytes, at + 2) {
                    Some(level) => close_of(bytes, at + 2, level),
                    None => Some(line_end(bytes, at)),
                };
                kept = end.unwrap_or(kept);
                out.extend(text[at..kept].chars().filter(|c| *c == '\n'));
                end
            }
            b'[' => match long_bracket(bytes, at) {
                Some(level) => close_of(bytes, at, level),
                None => Some(at + 1),
            },
            b'"' | b'\'' => string_end(bytes, at),
            _ => Some(at + 1),
        };
        let Some(end) = end else { return out };
        at = end;
    }
    out.push_str(&text[kept..]);
    out
}

/// Names can hold letters from outside ASCII in LuaJIT. Whole words are read
/// either way, so `ärepeat` is not taken for `repeat`.
fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte >= 0x80
}

fn word_end(bytes: &[u8], from: usize) -> usize {
    bytes[from..].iter().position(|&b| !is_word(b)).map_or(bytes.len(), |n| from + n)
}

fn line_end(bytes: &[u8], from: usize) -> usize {
    bytes[from..].iter().position(|&b| b == b'\n').map_or(bytes.len(), |n| from + n)
}

/// The number of `=` in a `[==[` at `at`, or `None` if there is none here.
fn long_bracket(bytes: &[u8], at: usize) -> Option<usize> {
    if bytes.get(at) != Some(&b'[') {
        return None;
    }
    let level = bytes[at + 1..].iter().take_while(|&&b| b == b'=').count();
    (bytes.get(at + 1 + level) == Some(&b'[')).then_some(level)
}

/// Past the `]==]` that closes the bracket opened at `at`.
fn close_of(bytes: &[u8], at: usize, level: usize) -> Option<usize> {
    let mut close = vec![b'='; level + 2];
    close[0] = b']';
    close[level + 1] = b']';
    let from = at + level + 2;
    bytes[from..].windows(close.len()).position(|w| w == close).map(|n| from + n + close.len())
}

/// Past the quote that closes the string opened at `at`. A string ends on
/// its own line unless the line break has a backslash in front of it, or
/// sits in the space that `\z` skips.
fn string_end(bytes: &[u8], at: usize) -> Option<usize> {
    let quote = bytes[at];
    let mut at = at + 1;
    loop {
        match *bytes.get(at)? {
            b'\\' if bytes.get(at + 1) == Some(&b'z') => {
                at += 2;
                while bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
                    at += 1;
                }
            }
            b'\\' if bytes.get(at + 1) == Some(&b'\r') && bytes.get(at + 2) == Some(&b'\n') => at += 3,
            b'\\' => at += 2,
            b'\n' => return None,
            byte if byte == quote => return Some(at + 1),
            _ => at += 1,
        }
    }
}

/// Lua's own compiler, under the names Arch gives it. Hyprland needs Lua to
/// run, so one of these is there on most desktops.
const COMPILERS: &[&[&str]] = &[&["luac", "-p", "--"], &["luac5.5", "-p", "--"], &["luac5.4", "-p", "--"], &["luajit", "-bl"]];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Loads,
    /// What the compiler said.
    Broken(String),
    /// There is no compiler here to ask.
    Unknown,
}

/// Whether Lua can read the file. Nothing in it is run.
pub fn check(path: &Path, sys: &dyn System) -> Verdict {
    for compiler in COMPILERS {
        let mut args = words(&compiler[1..]);
        args.push(path.to_string_lossy().into_owned());
        // An error here means the program is not installed.
        let Ok(out) = sys.run(compiler[0], &args) else { continue };
        if out.ok {
            return Verdict::Loads;
        }
        let why = out.stderr.trim().lines().next().unwrap_or("").to_string();
        return Verdict::Broken(why);
    }
    Verdict::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::fake::FakeSystem;

    /// `text` with `NEW` on a line of its own where the reader puts it.
    fn placed(text: &str) -> Option<String> {
        room_for_a_line(text).map(|at| format!("{}NEW\n{}", &text[..at], &text[at..]))
    }

    #[test]
    fn comments_are_taken_out_and_strings_are_not() {
        for (text, code) in [
            ("a = 1 -- one\nb = 2\n", "a = 1 \nb = 2\n"),
            ("-- o.bind()\n", "\n"),
            ("--[[ o.bind()\nx ]] y = 1\n", "\n y = 1\n"),
            ("--[==[ ]] ]==]z()", "z()"),
            ("x = \"a -- b\" -- c", "x = \"a -- b\" "),
            ("x = '--[[' y = 1", "x = '--[[' y = 1"),
            ("x = [[ -- kept ]] -- gone\n", "x = [[ -- kept ]] \n"),
            ("x = t[1] - -1 -- gr\u{fc}n\ny = '\u{fc}'", "x = t[1] - -1 \ny = '\u{fc}'"),
            // What is open at the end hides the rest.
            ("a() --[[ b()", "a() "),
            ("a() -- x\n\"b", "a() "),
            ("", ""),
        ] {
            assert_eq!(without_comments(text), code, "{text}");
        }
    }

    #[test]
    fn a_mark_at_the_start_of_the_file_stays_there() {
        assert_eq!(placed("\u{feff}return {}\n").unwrap(), "\u{feff}NEW\nreturn {}\n");
        assert_eq!(placed("\u{feff}-- mine\nreturn {}\n").unwrap(), "\u{feff}-- mine\nNEW\nreturn {}\n");
        assert_eq!(placed("\u{feff}x = 1\n").unwrap(), "\u{feff}x = 1\nNEW\n");
    }

    #[test]
    fn a_line_goes_at_the_end_of_a_file_that_returns_nothing() {
        for text in [
            "",
            "-- mine\n",
            "if x then\n  return\nend\n",
            "local f = function() return 1 end\n",
            "for i = 1, 3 do\nreturn\nend\n",
            "while x do return end\n",
            "repeat return until x\n",
            "o.bind(\"A\", \"b\", function()\nreturn 1\nend)\n",
            "returning = 1\n",
            "x.returned = 1\n",
            "-- return\n",
            "--[[\nreturn\n]]\n",
            "--[==[ ]] return ]==]\n",
            "x = \"return\"\n",
            "x = 'it\\'s \\\\'\n",
            "x = [[\nreturn\n]]\n",
            "x = [=[ ]] return ]=]\n",
            "x = \"a\\\nreturn\"\n",
            "x = \"a\\z\n   return\"\n",
            "x = t[t[1]]\n",
            "x = 0xend\n",
            "#!/usr/bin/lua return\nx = 1\n",
        ] {
            assert_eq!(placed(text), Some(format!("{text}NEW\n")), "{text}");
        }
    }

    #[test]
    fn a_line_goes_in_front_of_the_return_that_ends_a_file() {
        for (before, after) in [
            ("x = 1\n", "return x\n"),
            ("x = 1\n", "return\n"),
            ("x = 1\n", "return;\n"),
            ("x = 1\n", "return{ a = 1 }\n"),
            ("x = 1\n", "return {\n  a = 1,\n}\n"),
            ("x = 1\n", "return {\n  f = function()\n    return 2\n  end,\n}\n"),
            ("x = 1\n", "return function()\nreturn 2\nend\n"),
            ("x = 1\n", "return {\n  \"}\", -- }\n  [[ } ]],\n}\n-- the end\n\n"),
            ("x = 1\n", "return a\n  .. b\n"),
            ("x = 1\n", "return --[[ all of it ]] x"),
            ("x = 1\n", "  return x\n"),
            ("if a then return end\n", "return 1\n"),
            ("", "return {}\n"),
            // It shares its line, so the line is split.
            ("local M = {} ", "return M\n"),
        ] {
            assert_eq!(placed(&format!("{before}{after}")), Some(format!("{before}NEW\n{after}")), "{before}{after}");
        }
    }

    #[test]
    fn a_file_it_cannot_follow_is_not_guessed_at() {
        for text in [
            "x = {\n",
            "x = }\n",
            "if x then\n",
            "end\n",
            "x = \"open\n",
            "x = 'open",
            "x = [[ open\n",
            "--[[ open\nreturn\n",
            "return 1\nreturn 2\n",
        ] {
            assert_eq!(room_for_a_line(text), None, "{text}");
        }
    }

    #[test]
    fn the_first_compiler_that_is_installed_is_asked() {
        let file = Path::new("/c/input.lua");
        let sys = FakeSystem::default();
        assert_eq!(check(file, &sys), Verdict::Loads);
        assert!(sys.ran("luac -p -- /c/input.lua"));

        let sys = FakeSystem::default();
        sys.missing("luac").missing("luac5.5");
        sys.fail("luac5.4 -p -- /c/input.lua", "luac5.4: /c/input.lua:3: '<eof>' expected near 'hl'\n");
        assert_eq!(check(file, &sys), Verdict::Broken("luac5.4: /c/input.lua:3: '<eof>' expected near 'hl'".into()));

        for name in ["luac5.4", "luajit"] {
            sys.missing(name);
        }
        assert_eq!(check(file, &sys), Verdict::Unknown);
    }

    /// Holds the reader to Lua's own compiler over a folder of Lua files:
    ///
    ///     MAKASE_LUA_FILES=~/.config cargo test -- --ignored every_file_that_loads
    #[test]
    #[ignore = "needs luac and a folder of Lua files"]
    fn every_file_that_loads_still_loads_with_a_line_added() {
        fn collect(dir: &Path, files: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    collect(&path, files);
                } else if path.extension().is_some_and(|ext| ext == "lua") {
                    files.push(path);
                }
            }
        }
        let sys = crate::system::RealSystem;
        let mut files = Vec::new();
        collect(Path::new(&std::env::var("MAKASE_LUA_FILES").expect("set MAKASE_LUA_FILES")), &mut files);
        let copy = crate::system::fake::temp_paths().hypr_dir.join("copy.lua");
        let (mut read, mut bad) = (0, Vec::new());
        for file in files {
            let Ok(text) = std::fs::read_to_string(&file) else { continue };
            std::fs::write(&copy, &text).unwrap();
            if check(&copy, &sys) != Verdict::Loads {
                continue;
            }
            read += 1;
            let Some(at) = room_for_a_line(&text) else {
                bad.push(format!("{}: not followed", file.display()));
                continue;
            };
            std::fs::write(&copy, format!("{}\nMAKASE_WAS_HERE()\n{}", &text[..at], &text[at..])).unwrap();
            if let Verdict::Broken(why) = check(&copy, &sys) {
                bad.push(format!("{}: {why}", file.display()));
            }
        }
        println!("{read} files read");
        assert!(read > 0 && bad.is_empty(), "{}", bad.join("\n"));
    }
}
