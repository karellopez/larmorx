// SPDX-License-Identifier: Apache-2.0
//! `-sbatch`: the call given to a cluster's queue, SLURM's `sbatch` (`specs/recon-all-steps.md` §2, point 4), instead of being run here.

use larmorx_core::defects::FS_2454;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::{Process, Stop};

use crate::options::Options;
use crate::programs::{Call, Programs, Stream};
use crate::records::threads;
use crate::words::{Line, text, words};

/// The variable that names the account of every such call without `-sbatch-account`.
const ACCOUNT: &str = "FS_SBATCH_ACCOUNT";
const NO_ACCOUNT: &[u8] = b"ERROR: no sbatch account name. set environment variable FS_SBATCH_ACCOUNT to accountname\n       or specify with -sbatch-account accountname\n";

/// Gives the call to `sbatch` and ends with its status. SLURM takes a text for a shell and no program: the job is larmorx's own command in such a text
/// (`--wrap`), as the line that is printed says; with `reproduce` that line is FreeSurfer's, whose recon-all is a text itself.
pub(crate) fn submit(
    p: &mut Process,
    programs: &dyn Programs,
    o: &Options,
    partition: &[u8],
    args: &[Vec<u8>],
) -> Stop {
    let account = o.sbatch_account.as_deref().or(p.env.get(ACCOUNT));
    let Some(account) = account.map(<[u8]>::to_vec) else {
        p.put_out(NO_ACCOUNT);
        return Stop::Exit(1);
    };
    let subjects = o
        .subjects
        .as_deref()
        .or(p.env.get("SUBJECTS_DIR"))
        .unwrap_or(b".")
        .to_vec();
    let count = threads(o, p.env.get("FS_OMP_NUM_THREADS"));
    let subject = o.subject.as_deref().unwrap_or_default();
    let name = o.sbatch_name.as_deref().unwrap_or(subject);
    let folder = text![subjects, b"/sbatch"];
    if let Err(e) = std::fs::create_dir_all(path_of(&folder)) {
        let why = crate::system::why(&e);
        p.put_err(&text![b"larmorx: ", folder, b": ", why, b"\n"]);
    }
    let mut call: Line = words![
        "sbatch",
        text![b"--partition=", partition],
        "--nodes=1",
        "--time=2-0",
        "--ntasks-per-node=1",
        text![b"--cpus-per-task=", count],
        text![b"--account=", account],
        text![b"--job-name=", name],
        text![folder, b"/sbatch.", name, b".", minute(p)]
    ];
    let last = call.len() - 1;
    call[last].splice(..0, *b"--output=");
    let script = text![
        p.env.get("FREESURFER_HOME").unwrap_or_default(),
        b"/bin/recon-all"
    ];
    let theirs = [&call[..], &[script], args, &[b"-no-sbatch".to_vec()]].concat();
    // (the job's own words say how many threads it takes: a queue may start it without this environment)
    let own = programs.own(p.mode(), elsewhere(o, p.env.get("FS_OMP_NUM_THREADS")));
    let own = [&own[..], args, &[b"-no-sbatch".to_vec()]].concat();
    let own: Line = own.iter().map(|w| quoted(w)).collect();
    call.push(text![b"--wrap=", own.join(&b' ')]);
    let shown = if p.mode().reproduce() {
        theirs
    } else {
        call.iter().map(|w| quoted(w)).collect()
    };
    p.put_out(&text![shown.join(&b' '), b"\n"]);
    p.flush();
    let mut env = p.env.clone();
    env.set(b"SUBJECTS_DIR", &subjects);
    env.set(b"OMP_NUM_THREADS", &count);
    let call = Call {
        argv: &call,
        folder: b".",
        env: &env,
        mode: p.mode(),
        threads: None,
    };
    let done = programs.run(&call, &mut |from, said| match from {
        Stream::Out => p.put_out(said),
        Stream::Err => p.put_err(said),
    });
    match done {
        Ok(ended) => Stop::Exit(ended.status),
        Err(_) => {
            p.put_err(b"sbatch: Command not found.\n");
            Stop::Exit(1)
        }
    }
}

/// The number of threads that the call's own flags do not say, where the environment (or `larmorx --n-threads`) does.
fn elsewhere(o: &Options, env: Option<&[u8]>) -> Option<usize> {
    if o.threads.is_some() || o.parallel {
        return None;
    }
    let count = std::str::from_utf8(env?).ok()?.trim().parse().ok()?;
    (count > 0).then_some(count)
}

/// When the call was made, for the name of the job's text: FreeSurfer's has the year, the month, the hour and the minute, and no day (FS-2454).
fn minute(p: &mut Process) -> String {
    let now = p.now();
    let Some(t) = p.localtime(now) else {
        return String::new();
    };
    let (year, month) = (i64::from(t.year) + 1900, t.mon + 1);
    let reproduce = p.mode().reproduce();
    let told = if reproduce {
        "the day left out"
    } else {
        "the day in the name"
    };
    p.note(&FS_2454, told);
    let day = if reproduce {
        String::new()
    } else {
        format!(".{:02}", t.mday)
    };
    format!("{year}.{month:02}{day}.{:02}.{:02}", t.hour, t.min)
}

/// A word as a shell reads it back.
fn quoted(word: &[u8]) -> Vec<u8> {
    let plain = |c: &u8| c.is_ascii_alphanumeric() || b"-_./=:,+@%".contains(c) || *c >= 0x80;
    if !word.is_empty() && word.iter().all(plain) {
        return word.to_vec();
    }
    let inner: Vec<u8> = word
        .iter()
        .flat_map(|&c| {
            if c == b'\'' {
                b"'\\''".to_vec()
            } else {
                vec![c]
            }
        })
        .collect();
    text![b"'", inner, b"'"]
}
