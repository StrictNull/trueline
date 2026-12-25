//! Where a shared design comes from: one entry of `extends`.
//! The settings come with a repository, so nothing in them is trusted.

use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// A path, seen from the folder of the project.
    Folder,
    Git { address: String, tag: String },
    /// The name of an npm package.
    Package,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Source {
    text: String,
    pub kind: Kind,
    /// The folder of its copy, inside `design/shared`.
    pub name: String,
}

/// Text without what can be a password: `https://me:secret@host/a` becomes `https://host/a`. Also for what git says.
/// `ssh://git@host/a` stays, because that name is no secret, and the address does not work without it. Signs that steer a
/// terminal go too, because a server can send them.
pub fn masked(text: &str) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(start) = rest.find("://").map(|i| i + 3) {
        out += &rest[..start];
        rest = &rest[start..];
        let end = rest.find(|c: char| c.is_whitespace() || matches!(c, '\'' | '"' | '`' | '#')).unwrap_or(rest.len());
        let is_name = |before: &str| out.ends_with("ssh://") && !before.contains(':');
        let is_secret = |before: &str| before.contains(':') || !before.contains('/');
        let before_host = rest[..end].rfind('@').filter(|at| is_secret(&rest[..*at]) && !is_name(&rest[..*at]));
        rest = &rest[before_host.map_or(0, |at| at + 1)..];
    }
    (out + rest).replace(|c: char| c.is_control() && c != '\n', " ")
}

/// `git@host:group/design.git`, as people copy it from GitLab and GitHub.
fn is_short_ssh(text: &str) -> bool {
    text.split_once(':').is_some_and(|(host, _)| !host.contains('/') && host.find('@').is_some_and(|at| at > 0))
}

/// What git takes as the name of a tag. Anything else could mean more to git than a name.
fn is_tag(tag: &str) -> bool {
    let odd = |c: char| c.is_control() || c.is_whitespace() || "~^:?*[\\".contains(c);
    !tag.is_empty() && !tag.contains(odd) && !tag.starts_with(['-', '/', '.']) && !tag.ends_with(['/', '.'])
        && !["..", "//", "@{"].iter().any(|s| tag.contains(s))
}

/// A name that is a safe folder on every computer.
fn is_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// `acme.com`, `acme.com:8443` or `git@acme.com`.
fn check_host(host: &str) -> Result<(), &'static str> {
    let (user, host) = host.rsplit_once('@').map_or((None, host), |(user, host)| (Some(user), host));
    if user.is_some_and(|u| u.contains(':')) {
        return Err("has a password in it, and everyone who gets this file can read that. Leave it out, and sign in with git instead");
    }
    let (name, port) = host.split_once(':').map_or((host, None), |(name, port)| (name, Some(port)));
    let is_port = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    // A name that starts with a dash would be an option for the program that git starts.
    let is_fine = is_name(name) && port.is_none_or(is_port) && user.is_none_or(|u| !u.is_empty() && !u.starts_with('-'));
    if is_fine { Ok(()) } else { Err("does not name a server that git can reach") }
}

fn git(text: &str) -> Result<Kind, &'static str> {
    if text.contains(char::is_whitespace) {
        return Err("has a space in it");
    }
    let (address, tag) = text.split_once('#').ok_or(
        "needs a tag, such as `#v1.0.0` at the end. With a tag the design stays the same until you choose another one",
    )?;
    if !is_tag(tag) {
        return Err("does not end with the name of a tag, such as `#v1.0.0`");
    }
    let path = match address.split_once("://") {
        Some(("https" | "ssh", rest)) => {
            let (host, path) = rest.split_once('/').ok_or("has no path after the name of the server")?;
            check_host(host)?;
            path
        }
        Some(("file", rest)) => rest.strip_prefix('/').ok_or("has to be `file:///` and the whole path")?,
        None if is_short_ssh(address) => {
            let (host, path) = address.split_once(':').unwrap_or_default();
            check_host(host)?;
            path
        }
        _ => return Err("is no address that Trueline reads. Use `https://`, `ssh://`, `file:///` or `git@host:group/design.git`"),
    };
    if path.starts_with('-') {
        return Err("has a path that starts with a dash");
    }
    Ok(Kind::Git { address: address.into(), tag: tag.into() })
}

impl Source {
    pub fn read(text: &str) -> Result<Self, String> {
        let fail = |why: &str| format!("`{}` in `extends` {why}", masked(text));
        if text.contains(char::is_control) || text.trim() != text || text.is_empty() {
            return Err(fail("has a space or a line break where there should be none"));
        }
        let is_path = ["./", "../"].iter().any(|start| text.starts_with(start)) || matches!(text, "." | "..");
        let parts: Vec<&str> = text.split('/').collect();
        let kind = if text.contains('\\') || text.starts_with(['/', '~']) || text.as_bytes().get(1) == Some(&b':') {
            let why = "is a path that only works on one computer. Write it from the folder of this project, with /, such as ../brand";
            return Err(fail(why));
        } else if is_path {
            Kind::Folder
        } else if text.contains(['#', ':']) {
            git(text).map_err(fail)?
        } else if matches!(parts.as_slice(), [name] if is_name(name))
            || matches!(parts.as_slice(), [scope, name] if scope.strip_prefix('@').is_some_and(is_name) && is_name(name))
        {
            Kind::Package
        } else {
            let why = "is not a path, a git address or the name of a package. A path starts with ./ or ../, \
an address ends with a tag such as #v1.0.0, and a package is a name such as @acme/design";
            return Err(fail(why));
        };
        let name = match &kind {
            Kind::Folder => last(text).to_string(),
            Kind::Git { address, .. } => last(address).trim_end_matches(".git").to_string(),
            Kind::Package => text.trim_start_matches('@').replace('/', "-"),
        };
        if !is_name(&name) {
            let why = "ends without a name for its copy. The last part may have letters, digits, dots, dashes and underscores, as in ../brand";
            return Err(fail(why));
        }
        Ok(Self { text: text.into(), kind, name })
    }

    /// As it is in the settings. Use `to_string` for people, which leaves out what can be a password.
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// `git@host:design.git` has no slash.
fn last(path: &str) -> &str {
    path.trim_end_matches('/').rsplit(['/', ':']).next().unwrap_or(path)
}

impl TryFrom<String> for Source {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        Self::read(&text)
    }
}

impl From<Source> for String {
    fn from(source: Source) -> Self {
        source.text
    }
}

impl fmt::Display for Source {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&masked(&self.text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_kinds_and_the_name_of_each() {
        let git = |address: &str, tag: &str| Kind::Git { address: address.into(), tag: tag.into() };
        for (text, kind, name) in [
            ("../brand", Kind::Folder, "brand"),
            ("./packages/acme.design/", Kind::Folder, "acme.design"),
            ("../../My files/brand_2", Kind::Folder, "brand_2"),
            ("https://acme.com/group/design.git#v1.2.0", git("https://acme.com/group/design.git", "v1.2.0"), "design"),
            ("https://acme.com:8443/design#@acme/design@1.0.0", git("https://acme.com:8443/design", "@acme/design@1.0.0"), "design"),
            ("ssh://git@acme.com/group/design.git#v1", git("ssh://git@acme.com/group/design.git", "v1"), "design"),
            ("git@acme.com:acme/brand.git#v1", git("git@acme.com:acme/brand.git", "v1"), "brand"),
            ("git@acme.com:brand.git#v1", git("git@acme.com:brand.git", "v1"), "brand"),
            ("file:///srv/brand.git#v1", git("file:///srv/brand.git", "v1"), "brand"),
            ("@acme/design", Kind::Package, "acme-design"),
            ("acme-design", Kind::Package, "acme-design"),
        ] {
            let source = Source::read(text).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!((source.kind, source.name.as_str(), source.text.as_str()), (kind, name, text));
        }
    }

    #[test]
    fn what_is_refused_and_why() {
        for (text, why) in [
            ("", "a space or a line break"),
            (" ../brand", "a space or a line break"),
            ("../brand\n", "a space or a line break"),
            ("/Users/me/brand", "only works on one computer"),
            ("~/brand", "only works on one computer"),
            ("C:/brand", "only works on one computer"),
            ("..\\brand", "only works on one computer"),
            ("../..", "ends without a name"),
            ("../.brand", "ends without a name"),
            ("../-brand", "ends without a name"),
            ("packages/brand/design", "not a path, a git address or the name of a package"),
            ("@acme/../design", "not a path, a git address or the name of a package"),
            ("@acme/..", "not a path, a git address or the name of a package"),
            ("-rf", "not a path, a git address or the name of a package"),
            ("https://acme.com/design.git", "needs a tag"),
            ("git@acme.com:acme/design.git", "needs a tag"),
            ("https://acme.com/design.git#", "name of a tag"),
            ("https://acme.com/design.git#-v1", "name of a tag"),
            ("https://acme.com/design.git#v1:refs/heads/x", "name of a tag"),
            ("https://acme.com/design.git#../x", "name of a tag"),
            ("http://acme.com/design.git#v1", "no address that Trueline reads"),
            ("git://acme.com/design.git#v1", "no address that Trueline reads"),
            ("ext::sh -c 'touch /tmp/x'#v1", "has a space in it"),
            ("ext::sh#v1", "no address that Trueline reads"),
            ("fd::17/foo#v1", "no address that Trueline reads"),
            ("github:acme/design#v1", "no address that Trueline reads"),
            ("file://server/design.git#v1", "`file:///` and the whole path"),
            ("https://acme.com#v1", "has no path"),
            ("ssh://-oProxyCommand=x/design.git#v1", "does not name a server"),
            ("ssh://git@-oProxyCommand=x/design.git#v1", "does not name a server"),
            ("ssh://-x@acme.com/design.git#v1", "does not name a server"),
            ("ssh://acme.com:22a/design.git#v1", "does not name a server"),
            ("git@-oProxyCommand=x:design.git#v1", "does not name a server"),
            ("git@acme.com:-x/design.git#v1", "starts with a dash"),
            ("https://acme.com/.git#v1", "ends without a name"),
        ] {
            let error = Source::read(text).unwrap_err();
            assert!(error.contains(why), "{text}: {error}");
        }
    }

    #[test]
    fn a_password_is_refused_and_never_shown() {
        for text in ["https://me:s3cret@acme.com/design.git#v1", "https://me:s3c/ret@acme.com/design.git#v1", "https://me:s3cret@acme.com/design.git"] {
            let error = Source::read(text).unwrap_err();
            assert!(!error.contains("s3c") && error.contains("https://acme.com/design.git"), "{error}");
        }
        assert!(Source::read("https://me:s3cret@acme.com/design.git#v1").unwrap_err().contains("has a password in it"));
        // A name can be a key too, so people never see it.
        let source = Source::read("https://key123@acme.com/design.git#v1").unwrap();
        assert_eq!(source.to_string(), "https://acme.com/design.git#v1");
        assert_eq!(source.text(), "https://key123@acme.com/design.git#v1");
        let said = "fatal: unable to access 'https://ci:t0ken@acme.com/a.git/': no\nremote: see https://acme.com/help@now or git@acme.com:a";
        assert_eq!(masked(said), "fatal: unable to access 'https://acme.com/a.git/': no\nremote: see https://acme.com/help@now or git@acme.com:a");
        assert_eq!(masked("https://acme.com:8443/a#@acme/a@1"), "https://acme.com:8443/a#@acme/a@1");
        assert_eq!(masked("ssh://git@acme.com:22/a.git and ssh://me:secret@acme.com/b"), "ssh://git@acme.com:22/a.git and ssh://acme.com/b");
        assert_eq!(masked("remote: \u{1b}[2Jall is well\nfatal: no"), "remote:  [2Jall is well\nfatal: no");
    }
}
