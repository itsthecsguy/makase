//! Writing to files that belong to the user.
//!
//! Their contents are not written in place where that can be helped. A disk
//! that fills up halfway through would leave a config file cut short, and the
//! desktop reads these files as they change. The new text goes into a file
//! beside the old one, and takes its name only once every byte is on the disk.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

/// Puts `text` in the file at `path`. On an error the file is as it was.
///
/// A link is followed and the file behind it replaced, because many people
/// keep their config in a dotfiles folder and link to it from `~/.config`.
/// The file keeps its permissions.
///
/// Where the folder does not take a second file, or the file is a mount of its
/// own, the text is written into the file as it is.
///
/// `from` is the text that the new one was made of. When the file holds another
/// one by now, somebody else has saved it. It is left alone then, and this
/// returns `None`.
///
/// Returns the old file, open. A program that watches it hears of the change
/// only when nobody has the old file open any more.
pub fn replace(path: &Path, from: Option<&str>, text: &str) -> io::Result<Option<File>> {
    let real = std::fs::canonicalize(path)?;
    let meta = std::fs::metadata(&real)?;
    // Renaming over a file asks nothing of the file itself, only of its
    // folder. A file the user closed to writing is one they want left alone.
    if meta.permissions().readonly() {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "the file is read-only"));
    }
    let fresh = beside(&real)?;
    // The disk can take a while, so the old file is looked at after that.
    let written = write_new(&fresh, text, meta.permissions())
        .and_then(|new| new.sync_all())
        .and_then(|()| still(&real, from))
        .and_then(|old| if old.is_some() { std::fs::rename(&fresh, &real).map(|()| old) } else { Ok(None) });
    if !matches!(written, Ok(Some(_))) {
        let _ = std::fs::remove_file(&fresh);
    }
    match written {
        Err(why) if why.kind() == io::ErrorKind::PermissionDenied || why.raw_os_error() == Some(EBUSY) => match still(&real, from)? {
            Some(old) => write_in_place(&real, text).map(|()| Some(old)),
            None => Ok(None),
        },
        done => done,
    }
}

/// The file at `real`, open, unless it holds another text than `from`.
fn still(real: &Path, from: Option<&str>) -> io::Result<Option<File>> {
    let mut file = File::open(real)?;
    let Some(from) = from else { return Ok(Some(file)) };
    let mut now = Vec::new();
    file.read_to_end(&mut now)?;
    Ok((now == from.as_bytes()).then_some(file))
}

/// What renaming over a mounted file fails with, on Linux and macOS.
const EBUSY: i32 = 16;

/// The old text goes back if the new one does not fit.
fn write_in_place(real: &Path, text: &str) -> io::Result<()> {
    let old = std::fs::read(real)?;
    let written = std::fs::write(real, text);
    if written.is_err() {
        let _ = std::fs::write(real, old);
    }
    written
}

/// Writes a copy of the file at `path` with `text` in it, for a program to look
/// at. It is beside the file, or with the temporary files where that folder
/// takes no other. The caller removes it.
pub fn copy_with(path: &Path, text: &str) -> io::Result<PathBuf> {
    let real = std::fs::canonicalize(path)?;
    let permissions = std::fs::metadata(&real)?.permissions();
    let fresh = beside(&real)?;
    if write_new(&fresh, text, permissions.clone()).is_ok() {
        return Ok(fresh);
    }
    let _ = std::fs::remove_file(&fresh);
    let elsewhere = std::env::temp_dir().join(fresh.file_name().unwrap_or_default());
    write_new(&elsewhere, text, permissions).map(|_| elsewhere)
}

fn beside(real: &Path) -> io::Result<PathBuf> {
    let name = real.file_name().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "not a file"))?;
    // Hidden, and not ending in `.lua` or `.json`, so nothing loads it.
    let fresh = format!(".{}.makase-{}.new", name.to_string_lossy(), std::process::id());
    Ok(real.with_file_name(fresh))
}

/// Does not wait for the disk. A copy for a program to look at has no need of
/// it, and on a busy disk it can take a while.
fn write_new(fresh: &Path, text: &str, permissions: std::fs::Permissions) -> io::Result<File> {
    // Left by a process with this number that died halfway.
    let _ = std::fs::remove_file(fresh);
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(fresh)?;
    file.set_permissions(permissions)?;
    file.write_all(text.as_bytes())?;
    Ok(file)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::system::fake::temp_paths;
    use std::io::Seek;
    use std::os::unix::fs::{symlink, PermissionsExt};

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    #[test]
    fn the_text_is_replaced_and_the_permissions_stay() {
        let dir = temp_paths().hypr_dir;
        let file = dir.join("input.lua");
        std::fs::write(&file, "old").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o640)).unwrap();
        let mut old = replace(&file, Some("old"), "new text").unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new text");
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o640);
        assert_eq!(names(&dir), ["input.lua"], "nothing is left beside it");
        let mut text = String::new();
        old.rewind().unwrap();
        old.read_to_string(&mut text).unwrap();
        assert_eq!(text, "old", "the old file can still be read");
    }

    #[test]
    fn a_file_that_somebody_else_saved_is_left_alone() {
        let dir = temp_paths().hypr_dir;
        let file = dir.join("input.lua");
        std::fs::write(&file, "theirs").unwrap();
        assert!(replace(&file, Some("old"), "new").unwrap().is_none());
        // Also where the text would go into the file as it is.
        let mode = |mode| std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode)).unwrap();
        mode(0o555);
        let written = replace(&file, Some("old"), "new");
        mode(0o755);
        assert!(written.unwrap().is_none());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "theirs");
        assert_eq!(names(&dir), ["input.lua"]);
    }

    #[test]
    fn a_link_stays_a_link() {
        let paths = temp_paths();
        let (link, real) = (paths.hypr_dir.join("input.lua"), paths.home.join("dotfiles.lua"));
        std::fs::write(&real, "old").unwrap();
        symlink(&real, &link).unwrap();
        replace(&link, None, "new").unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(&real).unwrap(), "new");
        assert_eq!(names(&paths.hypr_dir), ["input.lua"]);
    }

    #[test]
    fn a_missing_or_read_only_file_is_an_error_and_is_left_alone() {
        let dir = temp_paths().hypr_dir;
        assert!(replace(&dir.join("gone.lua"), None, "x").is_err());
        assert!(names(&dir).is_empty());
        let file = dir.join("input.lua");
        std::fs::write(&file, "old").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o444)).unwrap();
        assert!(replace(&file, None, "new").is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "old");
        assert_eq!(names(&dir), ["input.lua"]);
    }

    #[test]
    fn a_folder_that_takes_no_new_file_is_no_obstacle() {
        let dir = temp_paths().hypr_dir;
        let file = dir.join("input.lua");
        std::fs::write(&file, "old").unwrap();
        let mode = |mode| std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode)).unwrap();
        mode(0o555);
        let written = replace(&file, None, "new");
        mode(0o755);
        written.unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "new");
        assert_eq!(names(&dir), ["input.lua"]);
    }

    /// A full disk, by way of the limit a process can put on the size of the
    /// files it writes. The limit counts for every thread, so the write runs
    /// in a second copy of the test program, which runs this one test.
    #[test]
    fn a_write_cut_off_halfway_leaves_the_file_whole() {
        const FILE: &str = "MAKASE_TEST_FULL_DISK";
        if let Some(file) = std::env::var_os(FILE).map(PathBuf::from) {
            assert!(replace(&file, None, &"y".repeat(9000)).is_err(), "the write should not fit");
            assert!(copy_with(&file, &"y".repeat(9000)).is_err(), "nor should the copy");
            return;
        }
        let dir = temp_paths().hypr_dir;
        let file = dir.join("bindings.lua");
        let before = "-- mine\n".repeat(500);
        std::fs::write(&file, &before).unwrap();
        // The limit is in blocks of 512 or 1,024 bytes, so 2 or 4 KB. SIGXFSZ
        // is ignored, and the write then fails as it does on a full disk.
        let out = std::process::Command::new("sh")
            .args([
                "-c",
                "trap '' XFSZ; ulimit -f 4; exec \"$0\" --exact files::tests::a_write_cut_off_halfway_leaves_the_file_whole",
            ])
            .arg(std::env::current_exe().unwrap())
            .env(FILE, &file)
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
        assert!(String::from_utf8_lossy(&out.stdout).contains("1 passed"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
        assert_eq!(names(&dir), ["bindings.lua"]);
    }
}
