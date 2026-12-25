//! Violations that existed when a project adopted Trueline.
//!
//! During migration they warn, while anything new blocks. The file can only shrink, and when it is
//! empty the migration is over. Line numbers are not stored, so moving code is not a violation.

use crate::finding::{Finding, Level, Status};
use crate::rules::physical;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// File, rule, text found.
pub type Key = (String, String, String);

/// The place of every pair of tokens. A colour can get its value in the file of a mode, and tomorrow in another one.
const TOKENS: &str = "design/tokens";

/// A contrast that is lower by less than this is the same one, measured or rounded in another way.
const SAME: f64 = 0.05;

#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Known {
    count: usize,
    /// The lowest contrast of these, when they are about that.
    ratio: Option<f64>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Baseline {
    known: BTreeMap<Key, Known>,
}

pub fn key(f: &Finding) -> Key {
    match f.contrast.as_ref().and_then(|c| c.name.clone()) {
        Some(name) => (TOKENS.into(), f.rule.to_string(), name),
        None => (f.file.clone(), f.rule.to_string(), f.found.clone()),
    }
}

impl Baseline {
    fn add(&mut self, key: Key, more: Known) {
        let known = self.known.entry(key).or_default();
        let lowest = known.ratio.into_iter().chain(more.ratio).min_by(f64::total_cmp);
        *known = Known { count: known.count + more.count, ratio: lowest };
    }

    /// Only violations that would block are recorded. Warnings never block, so they need no entry.
    pub fn record<'f>(findings: impl IntoIterator<Item = &'f Finding>) -> Self {
        let mut me = Self::default();
        for f in findings.into_iter().filter(|f| f.level == Level::Block) {
            me.add(key(f), Known { count: 1, ratio: f.contrast.as_ref().map(|c| c.ratio) });
        }
        me
    }

    pub fn len(&self) -> usize {
        self.known.values().map(|k| k.count).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.known.is_empty()
    }

    /// Marks known violations as existing and returns the baseline that is still needed. An entry that nobody could look at
    /// this time is still needed, such as one in a file with a mistake in its syntax.
    pub fn apply(&self, findings: &mut [Finding], files: &BTreeSet<String>, is_unseen: &dyn Fn(&Key) -> bool) -> Self {
        let mut left = self.known.clone();
        // Entries of files that are gone can be used by a file with the same violation, so a
        // rename does not look like new violations.
        let mut moved: BTreeMap<(String, String), Vec<Key>> = BTreeMap::new();
        for k in left.keys().filter(|k| !files.contains(&k.0)) {
            moved.entry((k.1.clone(), k.2.clone())).or_default().push(k.clone());
        }
        let mut used = Self::default();
        // First every class under the name that it had, and then those that got `start` or `end` for `left` or `right`.
        let blocking = (0..findings.len()).filter(|i| findings[*i].level == Level::Block);
        let rounds: Vec<(bool, usize)> = [false, true].into_iter().flat_map(|flips| blocking.clone().map(move |i| (flips, i))).collect();
        for (flips, i) in rounds {
            let f = &mut findings[i];
            let own = key(f);
            let is_left = |k: &Key| left.get(k).is_some_and(|k| k.count > 0);
            let from = if flips {
                let was = physical(&own.2).filter(|_| f.status == Status::New);
                was.map(|was| (own.0.clone(), own.1.clone(), was)).filter(is_left)
            } else if is_left(&own) {
                Some(own.clone())
            } else {
                moved.get(&(own.1.clone(), own.2.clone())).and_then(|ks| ks.iter().find(|k| is_left(k)).cloned())
            };
            let Some(known) = from.and_then(|from| left.get_mut(&from)) else { continue };
            known.count -= 1;
            let now = f.contrast.as_ref().map(|c| c.ratio);
            let ratio = match known.ratio.zip(now) {
                // The problem is known, and somebody made it worse.
                Some((was, now)) if now < was - SAME => {
                    f.message += &format!(" It was {was:.2}:1 when the baseline was written.");
                    Some(was)
                }
                both => {
                    f.status = Status::Existing;
                    both.map(|(was, now)| was.max(now)).or(now)
                }
            };
            used.add(own, Known { count: 1, ratio });
        }
        for (key, known) in left.into_iter().filter(|(key, known)| known.count > 0 && is_unseen(key)) {
            used.add(key, known);
        }
        used
    }

    /// A design without themes calls its colours the default ones. When it gets a second theme, they are those of the first.
    pub fn first_theme(&mut self, theme: &str) {
        let of_default = |k: &&Key| k.0 == TOKENS && k.2.ends_with(" (default)");
        for key in self.known.keys().filter(of_default).cloned().collect::<Vec<_>>() {
            let known = self.known.remove(&key).expect("key comes from this map");
            self.add((key.0, key.1, key.2.replace(" (default)", &format!(" ({theme})"))), known);
        }
    }

    /// One violation less, after `--fix` replaced it.
    pub fn remove(&mut self, file: &str, found: &str) {
        for (_, known) in self.known.iter_mut().filter(|(k, _)| k.0 == file && k.2 == found) {
            known.count = known.count.saturating_sub(1);
        }
        self.known.retain(|_, known| known.count > 0);
    }

    /// Records a violation that was there before, and gives whether it was known.
    pub fn follow(&mut self, f: &Finding) -> bool {
        let is_known = self.known.remove(&key(f)).is_some();
        self.add(key(f), Known { count: 1, ratio: f.contrast.as_ref().map(|c| c.ratio) });
        is_known
    }

    /// A known violation can name a class that is now written in another way, as in
    /// `text-white on bg-[var(--ink)]`. It is still the same violation.
    pub fn rename(&mut self, file: &str, from: &str, to: &str) {
        let names_it = |k: &&Key| k.0 == file && k.2 != from && k.2.split(' ').any(|w| w == from);
        for key in self.known.keys().filter(names_it).cloned().collect::<Vec<_>>() {
            let known = self.known.remove(&key).expect("key comes from this map");
            let found = key.2.split(' ').map(|w| if w == from { to } else { w }).collect::<Vec<_>>().join(" ");
            self.add((key.0, key.1, found), known);
        }
    }

    /// `text-white on bg-primary, 2.68:1`, with how many there are.
    pub fn to_json(&self) -> Value {
        let mut files = BTreeMap::<&str, BTreeMap<&str, BTreeMap<String, usize>>>::new();
        for ((file, rule, found), known) in &self.known {
            let found = known.ratio.map_or(found.clone(), |ratio| format!("{found}, {ratio:.2}:1"));
            files.entry(file).or_default().entry(rule).or_default().insert(found, known.count);
        }
        json!({ "version": 1, "files": files })
    }

    pub fn from_json(v: &Value) -> Result<Self, String> {
        if v["version"] != 1 {
            return Err("unknown baseline version".into());
        }
        let mut me = Self::default();
        for (file, rules) in v["files"].as_object().ok_or("`files` is missing")? {
            for (rule, found) in rules.as_object().ok_or("expected rules per file")? {
                for (text, n) in found.as_object().ok_or("expected counts per rule")? {
                    let count = n.as_u64().ok_or("counts must be whole numbers")? as usize;
                    let measured = || {
                        let (found, ratio) = text.rsplit_once(", ")?;
                        Some((found, Some(ratio.strip_suffix(":1")?.parse().ok()?)))
                    };
                    let (found, ratio) = measured().filter(|_| rule.starts_with("contrast-")).unwrap_or((text, None));
                    me.add((file.clone(), rule.clone(), found.to_string()), Known { count, ratio });
                }
            }
        }
        Ok(me)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finding::Contrast;

    fn f(file: &str, found: &str, line: usize) -> Finding {
        Finding {
            rule: "raw-size", level: Level::Block, status: Status::New, file: file.into(), line, column: 1,
            found: found.into(), message: String::new(), wcag: None, fix: None, contrast: None,
        }
    }

    /// A pair of tokens, in this file and mode today.
    fn pair(file: &str, name: &str, mode: &str, ratio: f64) -> Finding {
        let contrast = Contrast { ratio, group: Some("a".into()), name: Some(name.into()) };
        Finding { rule: "contrast-text", contrast: Some(contrast), ..f(file, &format!("a on b ({mode})"), 1) }
    }

    fn files(n: &[&str]) -> BTreeSet<String> {
        n.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn old_ones_pass_and_new_ones_block() {
        let base = Baseline::record(&[f("a", "w-[3px]", 1), f("a", "w-[3px]", 9)]);
        // The lines moved, one more of the same was added, and something new appeared.
        let mut now = vec![f("a", "w-[3px]", 5), f("a", "w-[3px]", 6), f("a", "w-[3px]", 7), f("a", "w-[4px]", 8)];
        base.apply(&mut now, &files(&["a"]), &|_| false);
        assert_eq!(now.iter().map(Finding::blocks).collect::<Vec<_>>(), [false, false, true, true]);
    }

    #[test]
    fn it_only_shrinks() {
        let base = Baseline::record(&[f("a", "x", 1), f("a", "y", 2), f("b", "z", 1)]);
        let mut now = vec![f("a", "x", 1), f("a", "new", 1)];
        let left = base.apply(&mut now, &files(&["a", "b"]), &|_| false);
        assert_eq!((base.len(), left.len()), (3, 1));
        // What was fixed cannot come back.
        let mut again = vec![f("a", "y", 2)];
        left.apply(&mut again, &files(&["a", "b"]), &|_| false);
        assert!(again[0].blocks());
        // Nobody could read `b` this time, so nobody knows whether something was fixed there.
        let kept = base.apply(&mut now, &files(&["a", "b"]), &|key| key.0 == "b");
        assert_eq!(kept, Baseline::record(&[f("a", "x", 1), f("b", "z", 1)]));
    }

    #[test]
    fn renaming_a_file_is_not_a_violation() {
        let base = Baseline::record(&[f("old", "x", 1)]);
        let mut now = vec![f("new", "x", 1), f("new", "x", 2)];
        base.apply(&mut now, &files(&["new"]), &|_| false);
        assert_eq!(now.iter().map(Finding::blocks).collect::<Vec<_>>(), [false, true]);
        // While the old file still exists, a copy counts as new.
        let mut copy = vec![f("new", "x", 1)];
        base.apply(&mut copy, &files(&["new", "old"]), &|_| false);
        assert!(copy[0].blocks());
    }

    #[test]
    fn a_class_with_a_new_name_is_not_a_violation() {
        let mut base = Baseline::record(&[f("a", "text-white on bg-[var(--ink)]", 1), f("a", "bg-[var(--ink)]", 1), f("b", "x on bg-[var(--ink)]", 1)]);
        base.rename("a", "bg-[var(--ink)]", "bg-ink");
        let want = [f("a", "text-white on bg-ink", 1), f("a", "bg-[var(--ink)]", 1), f("b", "x on bg-[var(--ink)]", 1)];
        assert_eq!(base, Baseline::record(&want));
    }

    /// `check` itself proposes `start-[21px]` for `left-[21px]`.
    #[test]
    fn a_class_that_flips_now_is_not_a_violation() {
        let base = Baseline::record(&[f("a", "left-[21px]", 1), f("a", "left-[21px]", 2), f("a", "hover:-mr-[7px]", 3)]);
        let after = |found: &[&str]| {
            let mut now: Vec<Finding> = found.iter().map(|found| f("a", found, 1)).collect();
            let left = base.apply(&mut now, &files(&["a"]), &|_| false);
            (now.iter().map(Finding::blocks).collect::<Vec<_>>(), left)
        };
        let all = ["start-[21px]", "left-[21px]", "hover:-me-[7px]"];
        assert_eq!(after(&all), (vec![false; 3], Baseline::record(&all.map(|found| f("a", found, 1)))));
        // One more than there were. The one that still has its old name comes first.
        assert_eq!(after(&["start-[21px]", "start-[21px]", "left-[21px]"]).0, [false, true, false]);
        assert_eq!(after(&["end-[21px]", "start-[22px]", "me-[7px]"]).0, [true; 3]);
    }

    #[test]
    fn a_pair_of_tokens_is_known_wherever_its_colour_is_set() {
        let mut base = Baseline::record(&[pair("design/tokens/modes/festival.json", "a on b (light)", "light, festival brand", 3.0)]);
        let blocks = |base: &Baseline, f: Finding| {
            let mut now = [f];
            let left = base.apply(&mut now, &files(&["design/tokens/modes/festival.json"]), &|_| false);
            (now[0].blocks(), left)
        };
        // The brand is gone, or the colours moved to a design that several projects share.
        for file in ["design/tokens/semantic.json", "design/shared/brand/tokens/semantic.json"] {
            assert!(!blocks(&base, pair(file, "a on b (light)", "light", 3.4)).0, "{file}");
        }
        assert!(blocks(&base, pair("design/tokens/semantic.json", "a on c (light)", "light", 3.4)).0);
        assert!(base.follow(&pair("design/shared/brand/tokens/semantic.json", "a on b (light)", "light", 3.0)));
        assert!(!base.follow(&pair("design/tokens/semantic.json", "a on c (light)", "light", 2.0)));
        assert_eq!(base.len(), 2);
        // Before there was a dark theme.
        let mut base = Baseline::record(&[pair("design/tokens/semantic.json", "a on b (default)", "default", 3.0)]);
        base.first_theme("light");
        assert!(!blocks(&base, pair("design/tokens/semantic.json", "a on b (light)", "light", 3.0)).0);
    }

    #[test]
    fn a_contrast_that_gets_worse_is_new() {
        let base = Baseline::from_json(&Baseline::record(&[pair("a", "a on b (light)", "light", 2.684)]).to_json()).unwrap();
        let after = |ratio: f64| {
            let mut now = [pair("a", "a on b (light)", "light", ratio)];
            let left = base.apply(&mut now, &files(&["a"]), &|_| false);
            (now[0].blocks(), now[0].message.clone(), left.to_json()["files"]["design/tokens"]["contrast-text"].to_string())
        };
        assert_eq!(after(2.684), (false, String::new(), r#"{"a on b (light), 2.68:1":1}"#.into()));
        assert_eq!(after(3.1), (false, String::new(), r#"{"a on b (light), 3.10:1":1}"#.into()), "what is won stays won");
        let said = " It was 2.68:1 when the baseline was written.";
        assert_eq!(after(1.03), (true, said.into(), r#"{"a on b (light), 2.68:1":1}"#.into()), "it is still there, so it does not count as repaired");
        // One that a person wrote without a number.
        let base = Baseline::from_json(&json!({ "version": 1, "files": { "design/tokens": { "contrast-text": { "a on b (light)": 1 } } } })).unwrap();
        assert_eq!(base.apply(&mut [pair("a", "a on b (light)", "light", 1.5)], &files(&["a"]), &|_| false).to_json()["files"]["design/tokens"]["contrast-text"],
            json!({ "a on b (light), 1.50:1": 1 }));
    }

    #[test]
    fn survives_a_round_trip() {
        let base = Baseline::record(&[f("a", "x, 2.00:1", 1), f("a", "x", 1), f("b", "y", 1)]);
        assert_eq!(Baseline::from_json(&base.to_json()).unwrap(), base);
        assert!(Baseline::from_json(&json!({ "version": 2 })).is_err());
    }
}
