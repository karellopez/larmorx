// SPDX-License-Identifier: Apache-2.0
//! `fs-check-version` (`specs/freesurfer-small-scripts.md` §12): whether this version of FreeSurfer may work on a subject.

use larmorx_fs_core::files::path_of;
use larmorx_fs_core::{Process, Stop};

use super::idle;
use crate::frame::{
    BUILD, Frame, Head, JOBS, VERSION, installed, line, make_folder, refuse, there, undefined,
    unrecognized, untraced, value,
};
use crate::shell::date;
use crate::temporary;

const PROGRAM: &str = "fs-check-version";
const REQUIRED: &str = "REQUIRE_FS_MATCH";
/// The word that the script takes for a variable that is not set.
const UNSET: &[u8] = b"NotSet";

pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let args = argv.get(1..).unwrap_or_default();
    if let Some(status) = idle(p, args, include_str!("version.txt")) {
        return Ok(status);
    }
    let home = installed(p, false)?;
    let (mut answer, mut subject, mut log) = (None, None, None);
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        match &flag[..] {
            b"--o" => answer = Some(value(p, flag, &mut rest)?),
            b"--s" => subject = Some(value(p, flag, &mut rest)?),
            b"--sd" => {
                let folder = value(p, flag, &mut rest)?;
                p.env.set(b"SUBJECTS_DIR", &folder);
            }
            b"--require-match" => p.env.set(REQUIRED.as_bytes(), b"1"),
            b"--no-require-match" => p.env.set(REQUIRED.as_bytes(), b"0"),
            b"--log" => log = Some(value(p, flag, &mut rest)?),
            b"--test" | b"--test-debug" => return test(p, home.as_deref()),
            b"--debug" => untraced(p, PROGRAM),
            _ => return Err(unrecognized(p, flag, args)),
        }
    }
    let Some(answer) = answer else {
        return Err(refuse(p, &[b"ERROR: must spec out file"]));
    };
    let Some(subjects) = p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec) else {
        return Err(undefined(p, "SUBJECTS_DIR"));
    };
    let folder = subject
        .as_ref()
        .map(|s: &Vec<u8>| [&subjects[..], b"/", s].concat());
    if let (Some(folder), Some(subject)) = (&folder, &subject)
        && !there(folder)
    {
        return Err(refuse(p, &[b"ERROR: cannot find ", subject]));
    }
    let _ = std::fs::remove_file(path_of(&answer));
    let mut f = Frame::new(p, PROGRAM, "Fs-Check-Version");
    if let Some(name) = log {
        f.log_to(name)?;
    }
    f.begin(
        &Head {
            home: home.as_deref(),
            subjects: Some(&subjects),
            listed: true,
            version: Some(VERSION),
            process: true,
            jobs: &JOBS,
        },
        args,
    );
    let allowed = allowed(&mut f, home.as_deref(), &subjects, subject.as_deref(), args)?;
    let digit = if allowed { "1" } else { "0" };
    let text = format!("{digit}\n");
    let _ = std::fs::write(path_of(&answer), text);
    f.tell(&[format!("#@#% {PROGRAM} match = {digit}").as_bytes()]);
    f.done();
    Ok(0)
}

/// A file's words on one line.
fn words_of(name: &[u8]) -> Vec<Vec<u8>> {
    let text = std::fs::read(path_of(name)).unwrap_or_default();
    let words = text.split(u8::is_ascii_whitespace);
    words
        .filter(|w| !w.is_empty())
        .map(<[u8]>::to_vec)
        .collect()
}

/// The rule.
fn allowed(
    f: &mut Frame,
    home: Option<&[u8]>,
    subjects: &[u8],
    subject: Option<&[u8]>,
    args: &[Vec<u8>],
) -> Result<bool, Stop> {
    let stamp = [home.unwrap_or_default(), b"/build-stamp.txt"].concat();
    let own = words_of(&stamp).join(&b' ');
    // (larmorx without FreeSurfer's folder: the version it follows)
    let this = if own.is_empty() {
        BUILD.trim_ascii_end().to_vec()
    } else {
        own.clone()
    };
    f.tell(&[b"Current FS Version ", &this]);
    let mut theirs = Vec::new();
    if let Some(subject) = subject {
        let folder = [subjects, b"/", subject, b"/scripts"].concat();
        let name = [&folder[..], b"/build-stamp.txt"].concat();
        if there(&name) {
            line(f.p, &[&[b"bstampfile exists ", &name[..]].concat()]);
        } else {
            let text = b"Subject does not have a bstampfile, copying ";
            line(f.p, &[&[text, &stamp[..]].concat()]);
            make_folder(f.p, &folder);
            let copied = std::fs::copy(path_of(&stamp), path_of(&name));
            if copied.is_err() && f.p.mode().fix() {
                let _ = std::fs::write(path_of(&name), BUILD);
            }
        }
        theirs = words_of(&name).join(&b' ');
        line(f.p, &[&[b"Subject FS Version: ", &theirs[..]].concat()]);
    }
    let given = f.p.env.get(REQUIRED).map(<[u8]>::to_vec);
    let list = [subjects, b"/fs-allowed-versions.txt"].concat();
    let listed = there(&list);
    let free = |f: &mut Frame, why: &str| {
        f.tell(&[format!("No constraints on version because {why}").as_bytes()]);
        Ok(true)
    };
    let sources = match (given.as_deref(), listed) {
        (Some(b"0"), _) => return free(f, "REQ=0"),
        (None, false) => return free(f, "REQ=UnSet and FsVerFile=NotThere"),
        (Some(word), false) if word == UNSET => {
            return Err(never(f, home, subjects, subject, &list, args));
        }
        (Some(b"1"), _) | (Some(b"2"), false) => {
            if subject.is_none() {
                return free(
                    f,
                    if given.as_deref() == Some(b"1") {
                        "REQ=1 but Subject=UnSpec"
                    } else {
                        "REQ=2 and fsav=NotThere and Subject=UnSpec"
                    },
                );
            }
            let same = this == theirs;
            let text: &[u8] = if same {
                b"Current FreeSurfer build stamp matches that in subject"
            } else {
                b"ERROR: subject and FreeSurfer build stamps do not match and a match is required"
            };
            f.tell(&[text]);
            return Ok(same);
        }
        (Some(word), _) if word != b"2" && word != UNSET => {
            let words = word.split(|&c| c == b':' || c.is_ascii_whitespace());
            let words = words.filter(|w| !w.is_empty());
            (REQUIRED, words.map(<[u8]>::to_vec).collect::<Vec<_>>())
        }
        _ => {
            let words = words_of(&list);
            let mut said: Vec<&[u8]> = vec![b"FSAV"];
            said.extend(words.iter().map(Vec::as_slice));
            f.tell_words(&said);
            ("fsav", words)
        }
    };
    let (name, versions) = sources;
    let (mut ours, mut own) = (false, false);
    for v in &versions {
        if *v == this {
            ours = true;
            f.tell(&[b"found a match with current FS version in REQUIRE_FS_MATCH"]);
        }
        if subject.is_some() && *v == theirs {
            own = true;
            f.tell(&[b"found a match with subject version in REQUIRE_FS_MATCH"]);
        }
    }
    let own = own || subject.is_none();
    if ours && own {
        f.tell(&[b"found a match with both current and subject"]);
        return Ok(true);
    }
    if !ours {
        let text = format!("ERROR: could not find a match for current version in {name}");
        f.tell(&[text.as_bytes()]);
    }
    if let Some(subject) = subject.filter(|_| !own) {
        if name == REQUIRED {
            line(f.p, &[&[b"ss 1 ", subject, b" 1 ", &theirs].concat()]);
            f.tell(&[
                b"ERROR: ---could not find a match for ",
                subject,
                b" subject version ",
                &theirs,
                b" in REQUIRE_FS_MATCH",
            ]);
        } else {
            f.tell(&[b"ERROR: could not find a match for subject version in fsav"]);
        }
    }
    f.tell(&[b"  Options are:"]);
    for v in &versions {
        f.tell(&[b"   ", v, b" ", &this]);
    }
    Ok(false)
}

/// The script's own end at the word that it takes for no word.
fn never(
    f: &mut Frame,
    home: Option<&[u8]>,
    subjects: &[u8],
    subject: Option<&[u8]>,
    list: &[u8],
    args: &[Vec<u8>],
) -> Stop {
    let now = f.p.now();
    let now = date(f.p, now);
    f.tell(&[&now]);
    f.tell(&[b"ERROR: fs-check-version should never get here"]);
    f.tell(&[b"FREESURFER_HOME ", home.unwrap_or_default()]);
    f.tell(&[b"SUBJECTS_DIR ", subjects]);
    f.tell(&[b"  fs-check-verion ", &args.join(&b' ')]);
    f.tell(&[b"  subject ", subject.unwrap_or(b"not specified")]);
    f.tell(&[b"  REQ = ", UNSET]);
    f.tell(&[b"  fsav ", list]);
    f.tell(&[b"  fsav does not exist"]);
    Stop::Exit(1)
}

/// The variable's value and the list's version.
type Setting<'a> = (Option<&'a [u8]>, Option<&'a [u8]>);
/// A subject's name, its version, and its answers under each setting.
type Tested<'a> = (&'a str, Option<&'a [u8]>, [u8; 9]);

/// `--test`: the script asked about four subjects under nine settings, its answers beside those it should give.
fn test(p: &mut Process, home: Option<&[u8]>) -> Result<i32, Stop> {
    const OTHER: &[u8] = b"ver-nomatch";
    let stamp = [home.unwrap_or_default(), b"/build-stamp.txt"].concat();
    let this = words_of(&stamp).join(&b' ');
    let this = if this.is_empty() {
        BUILD.trim_ascii_end().to_vec()
    } else {
        this
    };
    let base = p.base_temp_dir()?;
    let own = format!("/fs-check-version-test-{}", std::process::id());
    let folder = crate::frame::unused([&base[..], own.as_bytes()].concat());
    let list = [&folder[..], b"/fs-allowed-versions.txt"].concat();
    let both = [&this[..], b":", OTHER].concat();
    let settings: [Setting; 9] = [
        (Some(b"0"), None),
        (Some(b"1"), None),
        (Some(b"2"), None),
        (None, None),
        (Some(&this), None),
        (Some(OTHER), None),
        (None, Some(&this)),
        (None, Some(OTHER)),
        (Some(&both), None),
    ];
    // (the subject's version: none, made, this one, another; whether it may be used under each setting)
    let subjects: [Tested; 4] = [
        ("nosubject", None, *b"111110101"),
        ("mysubject", None, *b"111110101"),
        ("mysubject-match", Some(&this), *b"111110101"),
        ("mysubject-nomatch", Some(OTHER), *b"100100001"),
    ];
    let mut env = p.env.clone();
    env.set(b"SUBJECTS_DIR", &folder);
    for (k, (name, version, right)) in subjects.iter().enumerate() {
        for (n, (required, file)) in settings.iter().enumerate() {
            let _ = std::fs::remove_dir_all(path_of(&folder));
            let scripts = [&folder[..], b"/", name.as_bytes(), b"/scripts"].concat();
            if k > 0 {
                make_folder(
                    p,
                    if version.is_some() {
                        &scripts
                    } else {
                        &scripts[..scripts.len() - 8]
                    },
                );
            } else {
                make_folder(p, &folder);
            }
            let write = |name: &[u8], text: &[u8]| {
                let _ = std::fs::write(path_of(name), [text, b"\n"].concat());
            };
            if let Some(version) = version {
                write(&[&scripts[..], b"/build-stamp.txt"].concat(), version);
            }
            if let Some(file) = file {
                write(&list, file);
            }
            match required {
                Some(word) => env.set(REQUIRED.as_bytes(), word),
                None => env.remove(REQUIRED.as_bytes()),
            }
            let text = format!("\n\n\ns = {name} REQ = {n} ===================================\n");
            p.put_out(text.as_bytes());
            let answer = [&temporary::folder(p, &base)?[..], b"/answer"].concat();
            let mut argv = vec![PROGRAM.as_bytes().to_vec(), b"--o".to_vec(), answer.clone()];
            if k > 0 {
                argv.extend([b"--s".to_vec(), name.as_bytes().to_vec()]);
            }
            let before = std::mem::replace(&mut p.env, env.clone());
            let status = program(p, &argv).unwrap_or_else(Stop::status);
            p.env = before;
            let said = std::fs::read(path_of(&answer)).unwrap_or_default();
            let _ = std::fs::remove_dir_all(path_of(&answer).parent().unwrap_or(&path_of(&answer)));
            if status != 0 || said.first() != Some(&right[n]) {
                let _ = std::fs::remove_dir_all(path_of(&folder));
                return Err(refuse(
                    p,
                    &[b"TEST ERROR: another answer than ", &right[n..=n]],
                ));
            }
        }
    }
    let _ = std::fs::remove_dir_all(path_of(&folder));
    line(p, &[b"Found 0 errors"]);
    Ok(0)
}
