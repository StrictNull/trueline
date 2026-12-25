//! Writing files so that nobody loses what was in them.

use std::borrow::Cow;
use std::fs::{self, Metadata, OpenOptions};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use trueline_project::output::{has_tabs, with_tabs};

/// Why a file could not be written, with the name that people know it by.
pub fn why(file: &str, e: &io::Error) -> String {
    match e.kind() {
        ErrorKind::PermissionDenied => format!("{file} cannot be written, because you have no permission for it. Change that and try again"),
        _ => format!("{file}: {e}"),
    }
}

/// The text with the line ends and the tabs that the file has now. Without this, a file from Windows would get lines of both
/// kinds, and one new value would change every line of a file that the formatter of the project has given tabs.
fn like<'t>(text: &'t str, now: &str) -> Cow<'t, str> {
    let has_spaces = now.lines().any(|l| l.starts_with("  "));
    let text: Cow<'t, str> = if has_tabs(now) && !has_spaces && !has_tabs(text) { with_tabs(text).into() } else { text.into() };
    let is_windows = now.matches("\r\n").count() * 2 > now.matches('\n').count();
    if is_windows { text.replace("\r\n", "\n").replace('\n', "\r\n").into() } else { text }
}

/// The new text of a file, in a file of its own next to it, which takes the place of the old one in one step. A full disk or a
/// program that is stopped leaves the old one as it was. Without `finish` the new one goes away again.
pub struct Ready<'t> {
    place: PathBuf,
    text: Cow<'t, str>,
    /// `None` in a folder that takes no new files.
    near: Option<PathBuf>,
    /// The folders that were made for it, the deepest first.
    folders: Vec<PathBuf>,
}

impl<'t> Ready<'t> {
    pub fn new(path: &Path, text: &'t str) -> io::Result<Self> {
        let folder = path.parent().unwrap_or(Path::new(""));
        let folders = folder.ancestors().take_while(|f| !f.as_os_str().is_empty() && !f.exists()).map(Path::to_path_buf).collect();
        // A link stays a link.
        let place = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let mut name = place.file_name().unwrap_or_default().to_os_string();
        name.push(format!(".{}.tmp", std::process::id()));
        let near = place.with_file_name(name);
        let mut out = Self { place, text: text.into(), near: Some(near.clone()), folders };
        if !folder.as_os_str().is_empty() {
            fs::create_dir_all(folder)?;
        }
        let old = fs::metadata(&out.place).ok();
        if old.is_some() {
            // Another file in its place would not ask whether this one may change.
            OpenOptions::new().append(true).open(&out.place)?;
            out.text = like(text, &String::from_utf8_lossy(&fs::read(&out.place).unwrap_or_default()));
        }
        match fs::write(&near, &*out.text).and_then(|()| old.as_ref().map_or(Ok(()), |old| alike(&near, old))) {
            Err(e) if e.kind() == ErrorKind::PermissionDenied && old.is_some() => {
                let _ = fs::remove_file(&near);
                out.near = None;
            }
            done => done?,
        }
        Ok(out)
    }

    pub fn finish(mut self) -> io::Result<()> {
        if let Some(near) = self.near.take() {
            if fs::rename(&near, &self.place).is_ok() {
                return Ok(());
            }
            // Some other program has it open, or it is a place of its own in a container.
            let _ = fs::remove_file(&near);
        }
        fs::write(&self.place, &*self.text)
    }
}

impl Drop for Ready<'_> {
    fn drop(&mut self) {
        if let Some(near) = &self.near {
            let _ = fs::remove_file(near);
            // Only the empty ones go.
            self.folders.iter().for_each(|folder| _ = fs::remove_dir(folder));
        }
    }
}

/// Gives a file the owner and the rights of the one that it replaces.
#[cfg(unix)]
fn alike(near: &Path, old: &Metadata) -> io::Result<()> {
    use std::os::unix::fs::{MetadataExt, chown};
    let now = fs::metadata(near)?;
    if (now.uid(), now.gid()) != (old.uid(), old.gid()) {
        chown(near, Some(old.uid()), Some(old.gid()))?;
    }
    fs::set_permissions(near, old.permissions())
}

#[cfg(not(unix))]
fn alike(_: &Path, _: &Metadata) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, text: &str) -> io::Result<()> {
        Ready::new(path, text)?.finish()
    }

    #[test]
    fn a_file_keeps_its_line_ends_and_its_tabs() {
        let file = std::env::temp_dir().join(format!("trueline-ends-{}", std::process::id()));
        for (now, text, want) in [
            ("{\n\t\"a\": 1\n}\n", "{\n  \"a\": {\n    \"b\": 2\n  }\n}\n", "{\n\t\"a\": {\n\t\t\"b\": 2\n\t}\n}\n"),
            ("{\r\n\t\"a\": 1\r\n}\r\n", "{\n  \"a\": 2\n}\n", "{\r\n\t\"a\": 2\r\n}\r\n"),
            ("/**\n * A\n */\n\ta\n", "/**\n * A\n */\n   b\n", "/**\n * A\n */\n\t b\n"),
            // The app's own text has its own tabs, and a file with both kinds has nothing to follow.
            ("a\n\tb\n", "a\n\tb\n  c\n", "a\n\tb\n  c\n"),
            ("a\n\tb\n  c\n", "a\n  b\n", "a\n  b\n"),
            ("a\r\nb\r\n", "a\nb\r\nc\n", "a\r\nb\r\nc\r\n"),
            ("a\nb\n", "a\nb\nc\n", "a\nb\nc\n"),
            // Most of them decide, and a file with a few others is left as it is.
            ("a\r\nb\r\nc\n", "a\r\nb\nc\n", "a\r\nb\r\nc\r\n"),
            ("a\r\nb\nc\n", "a\r\nb\nd\n", "a\r\nb\nd\n"),
            ("", "a\n", "a\n"),
            ("one line", "a\n", "a\n"),
        ] {
            fs::write(&file, now).unwrap();
            write(&file, text).unwrap();
            assert_eq!(fs::read_to_string(&file).unwrap(), want, "{now:?}");
        }
        fs::remove_file(&file).unwrap();
        write(&file, "a\n").unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "a\n", "a new file");
        fs::remove_file(&file).unwrap();
    }

    #[test]
    fn a_file_is_written_as_a_whole_or_not_at_all() {
        let root = std::env::temp_dir().join(format!("trueline-disk-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let names = |folder: &Path| -> Vec<String> {
            let mut all: Vec<_> = fs::read_dir(folder).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
            all.sort();
            all
        };

        // Also in folders that are not there yet.
        write(&root.join("a/b/new.css"), "one").unwrap();
        write(&root.join("a/b/new.css"), "two").unwrap();
        assert_eq!(fs::read_to_string(root.join("a/b/new.css")).unwrap(), "two");
        assert_eq!(names(&root.join("a/b")), ["new.css"]);

        // What was only prepared leaves nothing behind, and no folder either.
        let ready = [Ready::new(&root.join("c/d/one"), "1").unwrap(), Ready::new(&root.join("c/two"), "2").unwrap()];
        assert!(!root.join("c/two").exists());
        ready.into_iter().rev().for_each(drop);
        assert_eq!(names(&root), ["a"]);

        #[cfg(unix)]
        {
            use std::os::unix::fs::{PermissionsExt, symlink};
            let (file, link) = (root.join("a/b/new.css"), root.join("a/link.css"));
            let set = |path: &Path, mode: u32| fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
            let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;

            // A link stays one, and the file keeps its rights.
            symlink("b/new.css", &link).unwrap();
            set(&file, 0o750);
            write(&link, "three").unwrap();
            assert!(link.is_symlink());
            assert_eq!((fs::read_to_string(&file).unwrap().as_str(), mode(&file)), ("three", 0o750));

            // One that nobody may change stays, also in a folder that takes new files.
            set(&file, 0o444);
            assert_eq!(write(&file, "four").unwrap_err().kind(), ErrorKind::PermissionDenied);
            assert_eq!((fs::read_to_string(&file).unwrap().as_str(), names(&root.join("a/b"))), ("three", vec!["new.css".to_string()]));

            // One that may change does, also in a folder that takes no new files.
            set(&file, 0o644);
            set(&root.join("a/b"), 0o555);
            write(&file, "five").unwrap();
            set(&root.join("a/b"), 0o755);
            assert_eq!((fs::read_to_string(&file).unwrap().as_str(), names(&root.join("a/b"))), ("five", vec!["new.css".to_string()]));
        }
        fs::remove_dir_all(&root).unwrap();
    }
}
