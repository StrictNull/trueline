//! Reads a shared design from a tag in a git repository. Nothing is ever checked out, so nothing in there can run.

use std::collections::BTreeMap;
use std::fs::{self, DirBuilder, File};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use std::{env, thread};
use trueline_project::Source;
use trueline_project::source::masked;

const LIMIT: Duration = Duration::from_secs(120);

/// Where git finds a repository when it runs in a hook of another one. From `git rev-parse --local-env-vars`.
const AROUND: [&str; 15] = [
    "GIT_ALTERNATE_OBJECT_DIRECTORIES", "GIT_CONFIG", "GIT_CONFIG_PARAMETERS", "GIT_CONFIG_COUNT", "GIT_OBJECT_DIRECTORY", "GIT_DIR",
    "GIT_WORK_TREE", "GIT_IMPLICIT_WORK_TREE", "GIT_GRAFT_FILE", "GIT_INDEX_FILE", "GIT_NO_REPLACE_OBJECTS", "GIT_REPLACE_REF_BASE",
    "GIT_PREFIX", "GIT_SHALLOW_FILE", "GIT_COMMON_DIR",
];

/// The commit of a tag, in a repository that is removed when this goes.
pub struct Tag {
    folder: PathBuf,
    pub commit: String,
    /// Mode and object of everything in `design`, by path.
    files: BTreeMap<String, (String, String)>,
}

impl Drop for Tag {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// A new folder that only this person can read.
fn new_folder() -> Result<PathBuf, String> {
    let mut make = DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut make, 0o700);
    let names = (0..100).map(|n| env::temp_dir().join(format!("trueline-{}-{n}", std::process::id())));
    for folder in names {
        match make.create(&folder) {
            Ok(()) => return Ok(folder),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("{}: {e}", folder.display())),
        }
    }
    Err(format!("there is no room for a new folder in {}", env::temp_dir().display()))
}

/// Ends git with everything that it started. A helper of git goes on waiting for the server otherwise.
fn end(git: &mut Child) {
    let list = Command::new("ps").args(["-A", "-o", "pid=,ppid="]).output().map(|o| o.stdout).unwrap_or_default();
    let list = String::from_utf8_lossy(&list);
    let mut tree = vec![git.id().to_string()];
    let mut next = 0;
    while let Some(parent) = tree.get(next).cloned() {
        let ids = list.lines().filter_map(|l| l.trim().split_once(' '));
        tree.extend(ids.filter(|(_, of)| of.trim() == parent).map(|(id, _)| id.to_string()));
        next += 1;
    }
    let _ = Command::new("kill").arg("-KILL").args(&tree).output();
    let _ = git.kill().and_then(|()| git.wait());
}

/// Runs git in the new repository, and gives what it prints. The error is what git says.
fn git(folder: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let file = |name: &str| File::create(folder.join(name)).map_err(|e| format!("{}: {e}", folder.display()));
    let mut git = Command::new("git");
    AROUND.iter().for_each(|name| _ = git.env_remove(name));
    // The addresses come from a settings file, so only these three ways to reach them, and no hook of this computer.
    git.env("GIT_ALLOW_PROTOCOL", "https:ssh:file").env("GIT_TERMINAL_PROMPT", "0").env("GIT_DIR", folder).env("LC_ALL", "C");
    git.args(["-c", "core.hooksPath=no-hooks", "-c", "gc.auto=0"]).args(args).current_dir(folder);
    // Files and no pipes, because a program that git started could keep a pipe open.
    git.stdin(Stdio::null()).stdout(file("said")?).stderr(file("problems")?);
    let mut child = git.spawn().map_err(|e| format!("git does not start: {e}"))?;
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if start.elapsed() > LIMIT {
            end(&mut child);
            return Err("git took longer than two minutes, so it was stopped".into());
        }
        thread::sleep(Duration::from_millis(5));
    };
    let read = |name: &str| fs::read(folder.join(name)).map_err(|e| format!("{}: {e}", folder.display()));
    if status.success() { read("said") } else { Err(masked(String::from_utf8_lossy(&read("problems")?).trim())) }
}

impl Tag {
    pub fn get(source: &Source, address: &str, tag: &str) -> Result<Self, String> {
        let mut me = Self { folder: new_folder()?, commit: String::new(), files: BTreeMap::new() };
        let text = |bytes: Vec<u8>| String::from_utf8_lossy(&bytes).trim().to_string();
        git(&me.folder, &["init", "--quiet", "--bare", "--template=", "."])?;
        let name = format!("refs/tags/{tag}");
        let fetch = ["fetch", "--quiet", "--depth", "1", "--no-tags", "--no-recurse-submodules", "--", address, name.as_str()];
        git(&me.folder, &fetch).map_err(|e| {
            if e.contains("couldn't find remote ref") {
                return format!(
                    "there is no tag called `{tag}` in {source}. Push the tag there first, or check its name. A branch does not work here, because a \
branch changes"
                );
            }
            format!("git cannot get {source}. It says: {e}")
        })?;
        let commit = git(&me.folder, &["rev-parse", "--verify", "--quiet", "FETCH_HEAD^{commit}"]);
        me.commit = text(commit.map_err(|_| format!("the tag `{tag}` in {source} is not of a commit"))?);
        let list = text(git(&me.folder, &["ls-tree", "-r", "-z", "--full-tree", &me.commit, "design"])?);
        for entry in list.split('\0') {
            if let Some((about, path)) = entry.split_once('\t')
                && let [mode, _, object] = about.split(' ').collect::<Vec<_>>()[..]
            {
                me.files.insert(path.into(), (mode.into(), object.into()));
            }
        }
        Ok(me)
    }

    /// Reads a file. `path` is inside `design/`.
    pub fn read(&self, path: &str) -> Result<Option<String>, String> {
        let path = format!("design/{path}");
        let is_link = |p: &&str| self.files.get(*p).is_some_and(|(mode, _)| mode == "120000");
        if let Some(link) = path.match_indices('/').map(|(i, _)| &path[..i]).chain([path.as_str()]).find(is_link) {
            return Err(format!("{link} is a link, and a shared design cannot have links in it"));
        }
        let Some((_, object)) = self.files.get(&path) else { return Ok(None) };
        let bytes = git(&self.folder, &["cat-file", "blob", object])?;
        String::from_utf8(bytes).map(Some).map_err(|_| format!("{path} is not text"))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn what_git_started_ends_with_it() {
        // A program that starts one that starts another one, as git does for https.
        let inner = "sleep 60 & echo $! >> \"$0\"; wait";
        let file = env::temp_dir().join(format!("trueline-end-{}", std::process::id()));
        let _ = fs::remove_file(&file);
        let mut git = Command::new("sh").args(["-c", "sh -c \"$1\" \"$0\" & echo $! >> \"$0\"; wait"]).arg(&file).arg(inner).spawn().unwrap();
        let ids = || fs::read_to_string(&file).unwrap_or_default().split_whitespace().map(str::to_string).collect::<Vec<_>>();
        let wait_for = |done: &dyn Fn() -> bool| (0..500).any(|_| done() || { thread::sleep(Duration::from_millis(10)); false });
        assert!(wait_for(&|| ids().len() == 2));
        end(&mut git);
        let is_alive = |id: &String| Command::new("kill").args(["-0", id]).output().unwrap().status.success();
        assert!(wait_for(&|| !ids().iter().any(is_alive)), "{:?} are still there", ids());
        fs::remove_file(&file).unwrap();
    }
}
