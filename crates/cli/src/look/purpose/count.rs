//! How often something occurs in an app, and when that is enough to say what is usual.

use super::Ranked;
use crate::look::paint::Slot;
use crate::look::parts::Part;
use std::collections::BTreeMap;

/// The classes that give a part its colour. One of a stylesheet has its dot, or it reads like the name of a colour.
pub(super) fn colored(part: &Part) -> Option<String> {
    let is_rule = |class: &str| part.rules.iter().any(|rule| rule.strip_prefix('.') == Some(class));
    Some(part.colored.as_ref()?.split(' ').map(|class| if is_rule(class) { format!(".{class}") } else { class.into() }).collect::<Vec<_>>().join(" "))
}

/// How often each value is used for one thing, in some of the parts. A file that nothing uses only speaks when no other one does.
pub(super) fn count_if<'p>(parts: impl IntoIterator<Item = &'p Part>, slot: Slot, hover: bool, dark: bool, fits: impl Fn(&str) -> bool) -> Ranked<'p> {
    let mut counts: [BTreeMap<&str, usize>; 2] = Default::default();
    for part in parts {
        if let Some(value) = part.get(slot, hover, dark).filter(|value| fits(value)) {
            *counts[usize::from(part.is_unused)].entry(value).or_default() += part.weight(slot, hover);
        }
    }
    let list = |counts: BTreeMap<&'p str, usize>| counts.into_iter().filter(|(_, n)| *n > 0).collect::<Vec<_>>();
    let [used, unused] = counts.map(list);
    let mut out = if used.is_empty() { unused } else { used };
    out.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    out
}

pub(super) fn count<'p>(parts: impl IntoIterator<Item = &'p Part>, slot: Slot, hover: bool, dark: bool) -> Ranked<'p> {
    count_if(parts, slot, hover, dark, |_| true)
}

/// The first one, when it is clearly more common than the next: half as much again, or three times when there are few of them.
pub(super) fn leader<'p>(list: &[(&'p str, usize)]) -> Option<(&'p str, usize)> {
    let next = list.get(1).map_or(0, |(_, n)| *n);
    list.first().copied().filter(|(_, n)| is_clear(*n, next))
}

pub(super) fn is_clear(n: usize, next: usize) -> bool {
    n >= 5 && n * 2 >= next * 3 || n >= 2 && n >= next * 3
}

/// Several steps of one colour, such as `gray-100` and `gray-200`, are one choice. The step that is used most stands for it.
pub(super) fn of_one_family<'p>(list: &[(&'p str, usize)]) -> Option<(&'p str, usize)> {
    let family = |name: &'p str| name.rsplit_once('-').filter(|(_, step)| step.parse::<u16>().is_ok()).map_or(name, |(family, _)| family);
    let mut sums: BTreeMap<&str, usize> = BTreeMap::new();
    list.iter().for_each(|(name, n)| *sums.entry(family(name)).or_default() += n);
    let mut sums: Vec<(&str, usize)> = sums.into_iter().collect();
    sums.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    let (most, n) = leader(&sums)?;
    list.iter().find(|(name, _)| family(name) == most).map(|(name, _)| (*name, n))
}

/// Something with a name for it is not what it is there for, when something else has that place this much more often.
pub(super) fn is_rare(named: usize, most: usize) -> bool {
    most >= 5 && most >= 3 * named
}

/// Those in a file that something uses, or all of them when there are none.
pub(super) fn in_use<'p>(parts: impl Iterator<Item = &'p Part>) -> Vec<&'p Part> {
    let (used, unused): (Vec<_>, Vec<_>) = parts.partition(|p| !p.is_unused);
    if used.is_empty() { unused } else { used }
}

/// How often a value is in the code.
pub(super) fn times<'p>(parts: impl IntoIterator<Item = &'p Part>, slot: Slot, value: &str) -> String {
    match in_use(parts.into_iter().filter(|p| p.get(slot, false, false) == Some(value))).iter().map(|p| p.shows(slot, false)).sum() {
        1 => "used once".into(),
        n => format!("used {n} times"),
    }
}

/// The most common of these lengths, when it is clearly that. Pages can share their voice, so these are parts of one.
pub(super) fn clear(lengths: impl Iterator<Item = (f64, f64)>) -> Option<f64> {
    let mut list: Vec<(f64, f64)> = Vec::new();
    for (length, voice) in lengths {
        match list.iter_mut().find(|(other, _)| (other - length).abs() < 1e-6) {
            Some((_, n)) => *n += voice,
            None => list.push((length, voice)),
        }
    }
    list.sort_by(|(_, a), (_, b)| b.total_cmp(a));
    let next = list.get(1).map_or(0.0, |(_, n)| *n);
    // Nine ninths are a little more or less than one.
    let is_least = |n: f64, least: f64| n > least - 1e-6;
    list.first().filter(|(_, n)| is_least(*n, next * 3.0) || is_least(*n, 5.0) && is_least(*n * 2.0, next * 3.0)).map(|(length, _)| *length)
}
