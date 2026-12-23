// SPDX-License-Identifier: Apache-2.0
//! File name patterns as tcsh reads them (§3, "Expansion of a word"): `*`, `?` and `[...]`, matched
//! piece by piece against the files.

use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::Path;

use super::tcsh::NotReproduced;

/// Whether a word is a pattern: it holds `*`, `?`, or a `[` and a `]` with a set between them.
pub(super) fn is_pattern(word: &[u8]) -> bool {
    let set = |(k, b): (usize, &u8)| {
        let inside = &word[k + 1..];
        let inside = inside.strip_prefix(b"^").unwrap_or(inside);
        *b == b'[' && inside.iter().skip(1).any(|b| *b == b']')
    };
    word.iter().enumerate().any(set) || word.iter().any(|b| matches!(b, b'*' | b'?'))
}

/// Whether `name` matches the pattern `p`, neither holding a `/`.
fn matches(p: &[u8], name: &[u8]) -> Result<bool, NotReproduced> {
    let Some((first, rest)) = p.split_first() else {
        return Ok(name.is_empty());
    };
    match first {
        b'*' => {
            for k in 0..=name.len() {
                if matches(rest, &name[k..])? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        b'?' => Ok(!name.is_empty() && matches(rest, &name[1..])?),
        b'[' => {
            let (not, set) = match rest.strip_prefix(b"^") {
                Some(set) => (true, set),
                None => (false, rest),
            };
            // a `]` first in the set is one of its characters
            let Some(end) = set.iter().skip(1).position(|b| *b == b']') else {
                return Ok(name.first() == Some(&b'[') && matches(rest, &name[1..])?);
            };
            let (set, after) = (&set[..=end], &set[end + 2..]);
            if set.len() > 2 && set[1..set.len() - 1].contains(&b'-') {
                return Err(NotReproduced); // a range: tcsh's order is its own (§5)
            }
            let Some(c) = name.first() else {
                return Ok(false);
            };
            Ok(set.contains(c) != not && matches(after, &name[1..])?)
        }
        c => Ok(name.first() == Some(c) && matches(rest, &name[1..])?),
    }
}

/// The files a pattern names, in the order of their bytes; relative names from `folder`.
pub(super) fn files(pattern: &[u8], folder: &Path) -> Result<Vec<Vec<u8>>, NotReproduced> {
    // a leading `^`: every piece that is a pattern names the files it does not match
    let (not, pattern) = match pattern.strip_prefix(b"^") {
        Some(rest) => (true, rest),
        None => (false, pattern),
    };
    let mut found = Vec::new();
    walk(Vec::new(), pattern, not, folder, &mut found)?;
    found.sort();
    Ok(found)
}

fn names(folder: &Path) -> Vec<Vec<u8>> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut names: Vec<_> = entries.map(|e| e.file_name().into_vec()).collect();
    names.extend([b".".to_vec(), b"..".to_vec()]);
    names
}

/// Adds the files named by `done` (matched already) and `rest` (from the start of a piece).
fn walk(
    done: Vec<u8>,
    rest: &[u8],
    not: bool,
    folder: &Path,
    found: &mut Vec<Vec<u8>>,
) -> Result<(), NotReproduced> {
    let at = |name: &[u8]| folder.join(std::ffi::OsStr::from_bytes(name));
    let end = rest.iter().position(|b| *b == b'/').unwrap_or(rest.len());
    let (piece, after) = rest.split_at(end);
    let slashes = after.iter().take_while(|b| **b == b'/').count();
    let (slashes, after) = after.split_at(slashes);
    let mut go = |name: &[u8], literal: bool| {
        let whole = [&done[..], name, slashes].concat();
        if !after.is_empty() {
            return if literal || at(&whole).is_dir() {
                walk(whole, after, not, folder, found)
            } else {
                Ok(())
            };
        }
        if whole.is_empty() || at(&whole).symlink_metadata().is_ok() {
            found.push(whole);
        }
        Ok(())
    };
    if !is_pattern(piece) {
        return go(piece, true);
    }
    let here = if done.is_empty() {
        folder.to_path_buf()
    } else {
        at(&done)
    };
    for name in names(&here) {
        if name.starts_with(b".") && !piece.starts_with(b".") {
            continue;
        }
        if matches(piece, &name)? != not {
            go(&name, false)?;
        }
    }
    Ok(())
}
