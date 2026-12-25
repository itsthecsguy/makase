//! Just enough of Lua to add a line to a file someone else wrote.
//!
//! Omarchy's Hyprland config is Lua, and a line cannot go just anywhere. A
//! `return` ends its block, so a line put after a file's last `return` stops
//! the whole file from loading. The user's shortcuts and settings go with it.
//!
//! This reads strings, comments, words and marks, and which of them open and
//! close a block. When it cannot follow a file to its end, it says so and
//! the file is left alone.

use crate::files;
use crate::system::{words, System};
use std::ops::Range;
use std::path::Path;

/// Said of a file that cannot be followed to its end.
pub const BROKEN: &str = "it has a Lua error in it already, so Makase left it alone";

#[derive(Debug, Clone, Copy)]
pub struct Token<'a> {
    pub at: usize,
    pub text: &'a str,
    /// How many blocks and brackets it is in. One that opens or closes counts
    /// as outside its own.
    pub depth: usize,
    pub in_function: bool,
}

/// Some editors put a mark at the start of a file, and Lua skips it.
fn start_of(text: &str) -> usize {
    text.len() - text.strip_prefix('\u{feff}').unwrap_or(text).len()
}

/// The words, strings, comments and marks of a file in order. `None` when a
/// string, a comment or a block is still open at the end, which is a file Lua
/// would not load.
pub fn tokens(text: &str) -> Option<Vec<Token<'_>>> {
    let bytes = text.as_bytes();
    let mut at = start_of(text);
    // Lua skips a first line that starts with `#`.
    if bytes.get(at) == Some(&b'#') {
        at = line_end(bytes, at);
    }
    let mut out = Vec::new();
    let mut open: Vec<&str> = Vec::new();
    while let Some(&byte) = bytes.get(at) {
        if byte.is_ascii_whitespace() {
            at += 1;
            continue;
        }
        let end = match byte {
            b'-' if bytes.get(at + 1) == Some(&b'-') => match long_bracket(bytes, at + 2) {
                Some(level) => close_of(bytes, at + 2, level)?,
                None => line_end(bytes, at),
            },
            b'[' if long_bracket(bytes, at).is_some() => close_of(bytes, at, long_bracket(bytes, at)?)?,
            b'"' | b'\'' => string_end(bytes, at)?,
            _ if is_word(byte) => word_end(bytes, at),
            _ => at + 1,
        };
        let word = &text[at..end];
        // `for` and `while` have a `do` of their own.
        let opens = matches!(word, "(" | "{" | "[" | "function" | "if" | "do" | "repeat");
        if matches!(word, ")" | "}" | "]" | "end" | "until") {
            open.pop()?;
        }
        out.push(Token {
            at,
            text: word,
            depth: open.len(),
            in_function: open.contains(&"function"),
        });
        if opens {
            open.push(word);
        }
        at = end;
    }
    open.is_empty().then_some(out)
}

/// Where in `text` a new line may go: a byte offset at the start of a line,
/// or right in front of a `return` that shares its line. `None` for a file that
/// cannot be followed to its end.
pub fn room_for_a_line(text: &str) -> Option<usize> {
    let tokens = tokens(text)?;
    let mut returns = tokens.iter().filter(|token| token.text == "return" && token.depth == 0);
    let Some(last) = returns.next() else { return Some(text.len()) };
    // Lua ends a file at its `return`. A second one is an error.
    if returns.next().is_some() {
        return None;
    }
    // With nothing but space in front of it, the whole line moves down.
    let start = text[..last.at].rfind('\n').map_or(start_of(text), |newline| newline + 1);
    Some(if text[start..last.at].trim().is_empty() { start } else { last.at })
}

/// The number of the line that `at` is on, from 1.
pub fn line_of(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

/// The line where Lua may leave the file after `from` and before its end, by a
/// `return` in an `if` or the like. What comes after it may never run. A `goto`
/// stays in the file.
pub fn may_leave(text: &str, from: usize) -> Option<usize> {
    let leaves = |token: &Token| token.at >= from && !token.in_function && token.text == "return" && token.depth > 0;
    tokens(text)?.into_iter().find(leaves).map(|token| line_of(text, token.at))
}

/// The whole line that ends in the comment `marker`, line break and all. A copy
/// of it that someone put in a comment does not count. Of two, Lua goes by the
/// last one.
///
/// `wrote` is the line as Makase left it. A user may have copied it and changed
/// the copy, so that very line is the one, and one that always runs before one
/// in an `if`. Without it the line has been changed, if only by a note after the
/// comment.
pub fn marked(text: &str, marker: &str, wrote: Option<&str>) -> Option<Range<usize>> {
    let tokens = tokens(text)?;
    let ends = |token: &&Token| token.text.trim_end() == marker;
    let last = || tokens.iter().rfind(ends);
    let found = match wrote {
        None => last(),
        Some(wrote) => {
            let same = tokens.iter().filter(ends).filter(|token| text[line_at(text, token.at)].trim() == wrote.trim());
            let noted = |token: &&Token| token.text.strip_prefix(marker).is_some_and(|rest| rest.starts_with(char::is_whitespace));
            same.max_by_key(|token| (token.depth == 0, token.at)).or_else(last).or_else(|| tokens.iter().rfind(noted))
        }
    };
    Some(line_at(text, found?.at))
}

/// How many lines end in the comment `marker`.
pub fn count(text: &str, marker: &str) -> usize {
    tokens(text).map_or(0, |tokens| tokens.iter().filter(|token| token.text.trim_end() == marker).count())
}

/// The whole line that `at` is on, line break and all.
pub fn line_at(text: &str, at: usize) -> Range<usize> {
    let start = text[..at].rfind('\n').map_or(start_of(text), |newline| newline + 1);
    start..text[at..].find('\n').map_or(text.len(), |newline| at + newline + 1)
}

/// Asks Lua whether it could read the file at `path` with `text` in it, before
/// anything is written there. Hyprland has kept quiet about a file that Lua
/// cannot read. One it could not read before is left for Hyprland to judge, and
/// what Lua said of it is returned.
pub fn accepts(path: &Path, text: &str, sys: &dyn System) -> Result<Option<String>, String> {
    let name = path.display().to_string();
    let refuse = |why: String| format!("Lua could not read {name} with the change in it, so Makase left it alone{why}");
    room_for_a_line(text).ok_or_else(|| refuse(String::new()))?;
    match check(path, sys) {
        Verdict::Loads => {}
        Verdict::Broken(why) => return Ok(Some(format!("Lua could not read {name} before this either, which can keep it from working: {why}"))),
        Verdict::Unknown => return Ok(None),
    }
    let copy = files::copy_with(path, text).map_err(|e| format!("could not write {name}: {e}"))?;
    let verdict = check(&copy, sys);
    let _ = std::fs::remove_file(&copy);
    match verdict {
        Verdict::Broken(why) => Err(refuse(format!(": {}", why.replace(&copy.display().to_string(), &name)))),
        _ => Ok(None),
    }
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
    fn a_marked_line_in_a_comment_is_not_the_one_makase_wrote() {
        let live = "x = 1 -- makase:7.0\r\n";
        for (before, after) in [
            ("-- x = 1 -- makase:7.0\n", "y = 2"),
            ("", "--[[\nx = 1 -- makase:7.0\n]]\n"),
            ("x = 0 -- makase:7.0\n", ""),
        ] {
            let text = format!("{before}{live}{after}");
            assert_eq!(&text[marked(&text, "-- makase:7.0", None).unwrap()], live, "{text}");
        }
        assert_eq!(marked("-- x = 1 -- makase:7.0\n", "-- makase:7.0", None), None);
        assert_eq!(marked("x = {\ny = 1 -- makase:7.0", "-- makase:7.0", None), None);
    }

    #[test]
    fn a_return_in_a_block_may_leave_the_file() {
        for (text, line) in [
            ("x = 1\nif x then return end\n", Some(2)),
            ("do\n  return\nend\n", Some(2)),
            ("for i = 1, 3 do\n  goto continue\n  ::continue::\nend\n", None),
            ("function f() if x then return end end\nreturn f\n", None),
            ("-- return\nx = \"goto\"\nreturn { f = function() return 1 end }\n", None),
        ] {
            assert_eq!(may_leave(text, 0), line, "{text}");
        }
        let text = "if x then return end\ny = 1\n";
        assert_eq!(may_leave(text, text.find('y').unwrap()), None);
    }

    #[test]
    fn a_line_is_told_from_a_changed_copy_of_it() {
        let (line, copy) = ("x = 1 -- makase:7.0", "x = 2 -- makase:7.0");
        for text in [
            format!("{line}\n{copy}\n"),
            format!("{copy}\n{line}\n"),
            format!("{line}\nif y then\n{line}\nend\n{copy}\n"),
        ] {
            let at = marked(&text, "-- makase:7.0", Some(line)).unwrap();
            assert_eq!((text[at.clone()].trim(), at.start), (line, text.find(line).unwrap()), "{text}");
        }
        let noted = format!("{line} mine\n");
        assert_eq!(marked(&noted, "-- makase:7.0", Some(line)), Some(0..noted.len()));
        assert_eq!(marked(&noted, "-- makase:7", Some("x = 1 -- makase:7")), None);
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
