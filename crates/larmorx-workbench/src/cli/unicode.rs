// SPDX-License-Identifier: Apache-2.0
//! Dashes and accents in arguments. Workbench brings every argument to Unicode's composed form and
//! turns every dash into `-`, names of files included (WB-01).

use larmorx_core::defects;

use super::grammar::Argument;
use super::run::Run;

/// Each character that Unicode takes apart and what it is made of; a blank behind those that are never
/// put together again.
const COMPOSED: &str = include_str!("composed.txt");
/// Each combining class and the characters that have it.
const CLASSES: &str = include_str!("classes.txt");

fn dash(c: char) -> bool {
    matches!(
        c,
        '\u{2010}'..='\u{2015}' | '\u{2212}' | '\u{2e3a}' | '\u{2e3b}' | '\u{fe63}' | '\u{ff0d}'
    )
}

/// Hangul's syllables are composed by arithmetic: the first of each kind, and how many there are.
const HANGUL: [(u32, u32); 4] = [(0xac00, 11172), (0x1100, 19), (0x1161, 21), (0x11a7, 28)];

/// The characters of the list: each, its first part, its second one, and whether the two are put together
/// again.
fn parts() -> impl Iterator<Item = (char, char, Option<char>, bool)> {
    COMPOSED.lines().filter_map(|l| {
        let again = !l.ends_with(' ');
        let mut c = l.strip_suffix(' ').unwrap_or(l).chars();
        Some((c.next()?, c.next()?, c.next(), again))
    })
}

fn class(c: char) -> u8 {
    if c < '\u{300}' {
        return 0;
    }
    let of = |l: &str| {
        let (n, all) = l.split_once(' ')?;
        all.contains(c).then(|| n.parse().ok())?
    };
    CLASSES.lines().find_map(of).unwrap_or(0)
}

fn apart(c: char, out: &mut Vec<char>) {
    let n = u32::from(c).wrapping_sub(HANGUL[0].0);
    if n < HANGUL[0].1 {
        let of = |k: usize, i: u32| char::from_u32(HANGUL[k].0 + i);
        out.extend(of(1, n / 588));
        out.extend(of(2, n % 588 / 28));
        out.extend(of(3, n % 28).filter(|_| n % 28 > 0));
        return;
    }
    match parts().find(|p| p.0 == c) {
        Some((_, a, b, _)) => {
            apart(a, out);
            out.extend(b);
        }
        None => out.push(c),
    }
}

fn together(a: char, b: char) -> Option<char> {
    let place = |c: char, k: usize| {
        u32::from(c)
            .checked_sub(HANGUL[k].0)
            .filter(|n| *n < HANGUL[k].1)
    };
    if let (Some(l), Some(v)) = (place(a, 1), place(b, 2)) {
        return char::from_u32(HANGUL[0].0 + (l * 21 + v) * 28);
    }
    if let (Some(s), Some(t)) = (place(a, 0), place(b, 3)) {
        return (s % 28 == 0 && t > 0).then(|| char::from_u32(HANGUL[0].0 + s + t))?;
    }
    parts()
        .find(|p| p.3 && p.1 == a && p.2 == Some(b))
        .map(|p| p.0)
}

/// A text in Unicode's composed form (normalisation form C).
fn composed(text: &str) -> String {
    let mut all = Vec::new();
    text.chars().for_each(|c| apart(c, &mut all));
    let mut all: Vec<(u8, char)> = all.into_iter().map(|c| (class(c), c)).collect();
    // marks behind one character stand in the order of their classes
    all.chunk_by_mut(|a, b| (a.0 == 0) == (b.0 == 0))
        .for_each(|run| run.sort_by_key(|c| c.0));
    let mut out: Vec<(u8, char)> = Vec::new();
    let mut base: Option<usize> = None;
    for (k, c) in all {
        if let Some(b) = base {
            let last = out.last().map_or(0, |l| l.0);
            let next_to = out.len() == b + 1;
            if (next_to || (last != 0 && last < k))
                && let Some(whole) = together(out[b].1, c)
            {
                out[b].1 = whole;
                continue;
            }
        }
        if k == 0 {
            base = Some(out.len());
        }
        out.push((k, c));
    }
    out.into_iter().map(|c| c.1).collect()
}

/// An argument as an option's name (composed, its dashes as `-`), and what Workbench says of the
/// characters in it that are no dashes.
pub fn seen(argument: &str) -> (String, Vec<String>) {
    if argument.is_ascii() {
        return (argument.to_owned(), Vec::new());
    }
    let whole = composed(argument);
    let codes = whole
        .chars()
        .filter(|&c| !c.is_ascii() && !dash(c))
        .flat_map(|c| c.encode_utf16(&mut [0; 2]).to_vec())
        .map(|code| format!("non-ascii character code {code} not recognized as dash/hyphen/minus"))
        .collect();
    (
        whole
            .chars()
            .map(|c| if dash(c) { '-' } else { c })
            .collect(),
        codes,
    )
}

/// A command's arguments in both forms.
pub struct Rewriting {
    pub args: Vec<Argument>,
    given: Vec<String>,
}

impl Rewriting {
    /// `given`: the arguments from the command's switch on.
    pub fn new(given: &[String], run: &mut Run) -> Rewriting {
        let fix = run.report.fix();
        let mut args = Vec::with_capacity(given.len());
        for (i, a) in given.iter().enumerate() {
            let (switch, codes) = seen(a);
            codes.into_iter().for_each(|c| run.report.info(c));
            if a.contains(dash) && (i == 0 || !fix) {
                let what = if i == 0 {
                    "operation switch"
                } else {
                    "argument"
                };
                run.report.warn(format!(
                    "replaced non-ascii hyphen/dash characters in {what} '{a}' with ascii '-'"
                ));
            }
            args.push(Argument {
                value: if fix { a.clone() } else { switch.clone() },
                switch,
            });
        }
        run.say();
        Rewriting {
            args,
            given: given.to_vec(),
        }
    }

    /// Says what the arguments behind the switch were taken for; `switches`: the places of those that
    /// were options.
    pub fn say(&self, switches: &[usize], run: &mut Run) {
        for (i, (a, given)) in self.args[1..].iter().zip(&self.given[1..]).enumerate() {
            if a.switch == *given {
                continue;
            }
            if !switches.contains(&i) {
                run.report
                    .defect(&defects::WB_01, "names and texts stay as they are given");
            } else if run.report.fix() && given.contains(dash) {
                run.report.warn(format!(
                    "replaced non-ascii hyphen/dash characters in argument '{given}' with ascii '-'"
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_composed_form() {
        for (given, want) in [
            ("cafe\u{301}", "caf\u{e9}"),
            ("caf\u{e9}", "caf\u{e9}"),
            // two marks in the wrong order, and one that stays
            ("a\u{301}\u{323}", "\u{1ea1}\u{301}"),
            ("a\u{302}\u{301}", "\u{1ea5}"),
            ("\u{212b}", "\u{c5}"),
            ("\u{1112}\u{1161}\u{11ab}", "\u{d55c}"),
            ("\u{d558}\u{11ab}", "\u{d55c}"),
            ("x\u{338}", "x\u{338}"),
            ("\u{958}", "\u{915}\u{93c}"),
        ] {
            assert_eq!(composed(given), want, "{given:?}");
        }
        let (switch, codes) = seen("\u{2013}\u{e9}\u{2212}");
        assert_eq!((switch.as_str(), codes.len()), ("-\u{e9}-", 1));
    }
}
