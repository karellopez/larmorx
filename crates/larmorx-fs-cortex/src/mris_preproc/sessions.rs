// SPDX-License-Identifier: Apache-2.0
//! FS-FAST's sessions (`specs/mris_preproc.md` §2): each session's map and registration, as volumes of `--iv`. The sessions' folders
//! are looked for as `getsesspath` does (seen from outside: `HANDOFF` item for the specification).

use larmorx_fs_core::env::os_bytes;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::{Process, Stop};

use super::options::{Options, Volume, named_by};
use crate::speech::{refuse, say};

/// The endings of a map, in the order they are looked for.
const ENDINGS: [&str; 7] = ["mgh", "mgz", "nii", "nii.gz", "bhdr", "img", "w"];

/// The sessions' volumes and subjects in the options.
pub(crate) fn taken(p: &mut Process, o: &mut Options) -> Result<(), Stop> {
    let asked = o.sessions.clone();
    let Some(list) = &asked.list else {
        return Ok(());
    };
    let need = |p: &mut Process, text: &str| refuse(p, &[text.as_bytes()]);
    let Some(analysis) = &asked.analysis else {
        return Err(need(p, "ERROR: need to specify --analysis with --sf"));
    };
    if asked.offset && asked.contrast.is_some() {
        return Err(need(
            p,
            "ERROR: cannot specify both --offset and --contrast",
        ));
    }
    if !asked.offset && asked.contrast.is_none() {
        return Err(need(
            p,
            "ERROR: need to specify --contrast or --offset with --sf",
        ));
    }
    let about = [&analysis[..], b"/analysis.info"].concat();
    if !path_of(&about).exists() {
        return Err(refuse(p, &[b"ERROR: cannot find ", &about]));
    }
    let folder = functional(p, &about)?;
    let folders = asked.folders.as_deref();
    let (found, complete) = paths(list, folders);
    if !complete {
        let more = folders.map_or(Vec::new(), |f| [b" -df ", f].concat());
        say(p, &[b"getsesspath -sf ", list, &more]);
        say(p, &[&found.join(&b' ')]);
        return Err(Stop::Exit(1));
    }
    let mut volumes = Vec::new();
    let mut own = Vec::new();
    for session in &found {
        let place = [&session[..], b"/", &folder].concat();
        let contrast = asked.contrast.as_deref().unwrap_or_default();
        let stem = [&place[..], b"/", analysis, b"/", contrast, b"/", &asked.map].concat();
        let file = map_of(p, &stem)?;
        let registration = [&place[..], b"/register.dat"].concat();
        if !path_of(&registration).exists() {
            return Err(refuse(p, &[b"ERROR: cannot find ", &registration]));
        }
        let named = named_by(p, &registration);
        volumes.push(Volume {
            file,
            registration,
            subject: named.join(&b' '),
        });
        own.extend(named);
    }
    if o.subjects.is_empty() {
        o.subjects = own;
    } else if o.subjects.len() != own.len() {
        say(p, &[b"ERROR: number of subjects does not equal the number"]);
        return Err(refuse(p, &[b"  of input fsfast sessions"]));
    } else if let Some(k) = (0..own.len()).find(|&k| o.subjects[k] != own[k]) {
        let number = format!("ERROR: {} mismatch: ", k + 1);
        return Err(refuse(
            p,
            &[number.as_bytes(), &o.subjects[k], b" vs ", &own[k]],
        ));
    }
    o.volumes = volumes;
    Ok(())
}

/// The functional folder of an analysis: the word after `fsd`.
fn functional(p: &mut Process, about: &[u8]) -> Result<Vec<u8>, Stop> {
    let text = std::fs::read(path_of(about)).unwrap_or_default();
    let words = |l: &[u8]| -> Vec<Vec<u8>> {
        let words = l.split(|c| b" \t".contains(c)).filter(|w| !w.is_empty());
        words.map(<[u8]>::to_vec).collect()
    };
    let mut found = text
        .split(|&c| c == b'\n')
        .map(words)
        .filter(|w| w.first().is_some_and(|w| w == b"fsd"))
        .filter_map(|w| w.get(1).cloned());
    let first = found.next();
    if first.is_some() && found.next().is_some() {
        // (the script's shell, which cannot keep two names in one)
        p.put_err(b"set: Variable name must contain alphanumeric characters.\n");
        return Err(Stop::Exit(1));
    }
    Ok(first.unwrap_or_default())
}

/// A map's file: the first ending that is there.
fn map_of(p: &mut Process, stem: &[u8]) -> Result<Vec<u8>, Stop> {
    let mut endings = ENDINGS;
    if p.env.get("FSF_OUTPUT_FORMAT") == Some(b"nii.gz") {
        endings.swap(2, 3);
    }
    let names = endings.map(|e| [stem, b".", e.as_bytes()].concat());
    let mut found = names.into_iter().filter(|n| path_of(n).exists());
    let Some(first) = found.next() else {
        return Err(refuse(p, &[b"ERROR: could not determine file for ", stem]));
    };
    if found.next().is_some() {
        let text: [&[u8]; 5] = [
            b"WARNING: multiple formats found for ",
            stem,
            b"\n  USING: ",
            &first,
            b"\n",
        ];
        p.put_err(&text.concat());
    }
    Ok(first)
}

/// The words of a file, or what is said of one that is not there.
fn words_of(name: &[u8]) -> Result<Vec<Vec<u8>>, Vec<u8>> {
    let path = path_of(name);
    if !path.exists() {
        return Err([b"ERROR: ", name, b" does not exist"].concat());
    }
    let text = std::fs::read(path).unwrap_or_default();
    let words = text
        .split(|c| b" \t\n".contains(c))
        .filter(|w| !w.is_empty());
    Ok(words.map(<[u8]>::to_vec).collect())
}

/// The sessions' folders, and whether every session stands for one (else what `getsesspath` says, word by word).
fn paths(list: &[u8], folders: Option<&[u8]>) -> (Vec<Vec<u8>>, bool) {
    let said = |text: Vec<u8>| {
        let words = text.split(|c| b" \n".contains(c)).filter(|w| !w.is_empty());
        (words.map(<[u8]>::to_vec).collect(), false)
    };
    let (names, places) = match (words_of(list), folders.map(words_of)) {
        (Err(text), _) | (_, Some(Err(text))) => return said(text),
        (Ok(names), places) => (names, places.map(Result::unwrap_or_default)),
    };
    if names.is_empty() {
        return said(b"ERROR: no sessions specified".to_vec());
    }
    let mut roots = Vec::new();
    // (no list of folders, or an empty one: the current folder is not looked in for the latter)
    for name in places.unwrap_or_else(|| vec![b".".to_vec()]) {
        let Some(root) = whole(&name) else {
            return said([b"ERROR: path ", &name[..], b" does not exist"].concat());
        };
        roots.push(root);
    }
    let mut text = Vec::new();
    let mut found: Vec<Vec<u8>> = Vec::new();
    for name in &names {
        let places = roots.iter().map(|r| [&r[..], b"/", name].concat());
        let own: Vec<Vec<u8>> = places.filter(|n| path_of(n).exists()).collect();
        match own.len() {
            0 => text
                .extend_from_slice(&[b"ERROR: cound not find session ", &name[..], b"\n"].concat()),
            1 => {}
            _ => {
                let all = own.join(&b'\n');
                text.extend_from_slice(
                    &[
                        b"ERROR: found multiple sessions  for ",
                        &name[..],
                        b"\n",
                        &all,
                        b"\n",
                    ]
                    .concat(),
                );
            }
        }
        found.extend(own);
    }
    let mut twice: Vec<&Vec<u8>> = Vec::new();
    for (k, one) in found.iter().enumerate() {
        if found[..k].contains(one) && !twice.contains(&one) {
            twice.push(one);
            text.extend_from_slice(
                &[b"ERROR: ", &one[..], b" is specified multiple times\n"].concat(),
            );
        }
    }
    if text.is_empty() {
        return (found, true);
    }
    text.extend_from_slice(&found.join(&b' '));
    said(text)
}

/// A folder's own place, its links followed.
fn whole(name: &[u8]) -> Option<Vec<u8>> {
    let path = std::fs::canonicalize(path_of(name)).ok()?;
    let name = os_bytes(path.as_os_str());
    // (Windows' long form of a name)
    Some(name.strip_prefix(br"\\?\").unwrap_or(&name).to_vec())
}
