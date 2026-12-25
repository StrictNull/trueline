//! Code can be nested deeper than anything can read it, above all when a program wrote it. What reads code calls itself for
//! every level, and a program that runs out of stack ends at once, without a word about the file. So this looks first.

/// More levels than people and their tools write, and fewer than fit on the stack that `trueline` gives its threads.
const MOST: usize = 5_000;

pub(crate) fn is_too_deep(code: &str) -> bool {
    levels(code) > MOST
}

/// How many brackets and elements are open at the deepest place. Without a parser that is a guess, and a low one is better:
/// what is in quotes does not count, and what nobody closes is gone with the bracket around it.
fn levels(code: &str) -> usize {
    let bytes = code.as_bytes();
    let (mut open, mut most, mut i) = (Vec::new(), 0, 0);
    while let Some(&b) = bytes.get(i) {
        let next = bytes.get(i + 1).copied().unwrap_or_default();
        let in_name = i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || matches!(bytes[i - 1], b'_' | b'$'));
        let (closes, length) = match (b, next) {
            (b')', _) => (b'(', 1),
            (b']', _) => (b'[', 1),
            (b'}', _) => (b'{', 1),
            (b'<', b'/') | (b'/', b'>') => (b'<', 2),
            _ => (0, 1),
        };
        if closes != 0 {
            open.truncate(open.iter().rposition(|o| *o == closes).unwrap_or(open.len()));
        } else if matches!(b, b'(' | b'[' | b'{') || b == b'<' && !in_name && (next.is_ascii_alphabetic() || next == b'>') {
            // `a<b` and `Array<string>` are no elements.
            open.push(b);
            most = most.max(open.len());
        } else if b == b'\\' {
            i += 1;
        } else if matches!(b, b'"' | b'`') || b == b'\'' && !in_name {
            i = end_of_text(bytes, i).unwrap_or(i);
        }
        i += length;
    }
    most
}

/// Where the text ends that starts with this quote. `None` for a quote alone, as in `5" wide`.
fn end_of_text(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start + 1;
    loop {
        match *bytes.get(i)? {
            b if b == bytes[start] => return Some(i),
            b'\n' if bytes[start] != b'`' => return None,
            b'\\' => i += 2,
            _ => i += 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_are_counted_without_a_parser() {
        for (code, want) in [
            ("", 0),
            ("f(1); g([2], { a: 3 });", 2),
            ("<ul>{all.map((a) => (<li key={a}>{a}</li>))}</ul>", 6),
            ("<><br/><hr /><p></p></>", 2),
            // Types and sums are no elements.
            ("type A = Map<string, Set<number>>; type B = Array<A>; const c = 1<d;", 0),
            // Brackets in a text are part of the text, and an apostrophe does not start one.
            ("const a = '(('; const b = \"[[\"; const c = `<br><br>${d}<br>`; const e = /\\(\\(/;", 0),
            ("<p>It isn't (all) that's 5\" wide</p>", 2),
            ("const a = 'it\\'s ((';", 0),
            // What nobody closes does not add up, as in a list of smileys without quotes.
            ("f({ a: /[(]/ }); f({ a: /[(]/ }); f({ a: /[(]/ });", 4),
            ("(((( ]", 4),
        ] {
            assert_eq!(levels(code), want, "{code}");
        }
        for (start, end) in [("(", ")"), ("[", "]"), ("{a:", "}"), ("<div>", "</div>"), ("<>", "</>"), ("<A b={", "}/>"), ("() => { return ", "}")] {
            let code = |n: usize| format!("export const deep = {}1{};", start.repeat(n), end.repeat(n));
            assert!(is_too_deep(&code(MOST + 1)) && !is_too_deep(&code(MOST / 2)), "{start}");
            // Next to each other is not in each other.
            assert!(!is_too_deep(&format!("{start}1{end};\n").repeat(MOST + 1)), "{start}");
        }
    }
}
