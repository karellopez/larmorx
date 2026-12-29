// SPDX-License-Identifier: Apache-2.0
//! `larmorx fetch`: the files from outside that larmorx's programs need ([`larmorx_core::assets`]), listed,
//! fetched ahead (all of them, a software family's, one set) and checked.

use std::io::Write;
use std::path::PathBuf;

use larmorx_core::assets::{self, Env, Service, Set, State, TABLE, Talk, size};

use crate::EXIT_USAGE;

/// The exit status of a run that a person stopped (the shell's: 128 and the signal's number).
pub const EXIT_STOPPED: u8 = 130;

/// What a run needs besides its arguments.
pub struct Run<'a> {
    pub prog: &'a str,
    pub env: Env<'a>,
    pub table: &'a [Set],
    /// Whether a person wants to stop it.
    pub stop: Option<&'a (dyn Fn() -> bool + Sync)>,
}

/// The service's lines on standard error, as larmorx's own.
pub(crate) struct Lines<'a> {
    pub err: &'a mut dyn Write,
    pub stop: Option<&'a (dyn Fn() -> bool + Sync)>,
}

impl Talk for Lines<'_> {
    fn say(&mut self, line: &str) {
        let _ = writeln!(self.err, "larmorx: {line}");
    }

    fn stop(&mut self) -> bool {
        self.stop.is_some_and(|stop| stop())
    }
}

fn usage(prog: &str) -> String {
    format!(
        "Usage: {prog} fetch                               what there is to fetch, and what is there
       {prog} fetch all                           everything
       {prog} fetch <family or set> ...           a software family's files, or one set
       {prog} fetch fsl-standard <package>        FSL's from a copy of its package (a file or an address)
       {prog} fetch --check [<family or set> ...] every checksum again; nothing is fetched

larmorx's programs need some files that it does not hold: atlases, standard images, templates. Each fetches
its own at the first use, from their owners' servers, into larmorx's data cache; this command brings them
ahead. {} names the cache's folder (a filled one can be copied to a computer without a
network); with {}=1 nothing is ever fetched.
",
        assets::CACHE_ENV,
        assets::OFFLINE_ENV
    )
}

/// Runs `larmorx fetch <args>`: the exit status.
pub fn run(args: &[String], run: &Run<'_>, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut check = false;
    let mut words: Vec<&str> = Vec::new();
    for a in args {
        match a.as_str() {
            "-h" | "--help" => {
                let _ = out.write_all(usage(run.prog).as_bytes());
                return 0;
            }
            "--check" => check = true,
            option if option.starts_with('-') => {
                let _ = write!(
                    err,
                    "error: unknown option '{option}'\n\n{}",
                    usage(run.prog)
                );
                return EXIT_USAGE;
            }
            word => words.push(word),
        }
    }
    let known = |w: &str| w == "all" || run.table.iter().any(|s| s.family == w || s.name == w);
    // `fsl-standard <package>`: a second word that names nothing here is the package
    let mut copy = None;
    if let ["fsl-standard", package] = words[..]
        && !check
        && !known(package)
    {
        copy = Some(package);
        words.pop();
    }
    if let Some(wrong) = words.iter().find(|w| !known(w)) {
        let mut names: Vec<&str> = vec!["all"];
        for s in run.table {
            for n in [s.family, s.name] {
                if !names.contains(&n) {
                    names.push(n);
                }
            }
        }
        let _ = writeln!(
            err,
            "error: nothing to fetch is named '{wrong}': {}\n\nRun '{} fetch --help' for usage.",
            names.join(", "),
            run.prog
        );
        return EXIT_USAGE;
    }
    let named = |s: &Set| {
        words
            .iter()
            .any(|w| *w == "all" || *w == s.family || *w == s.name)
    };
    let sets: Vec<&Set> = run
        .table
        .iter()
        .filter(|s| words.is_empty() || named(s))
        .collect();
    match (check, words.is_empty()) {
        (true, all) => check_sets(run, &sets, !all, out, err),
        (false, true) => list(run, out, err),
        (false, false) => fetch_sets(run, &sets, copy, out, err),
    }
}

fn service<'a>(run: &Run<'a>, lines: &'a mut Lines<'_>) -> Service<'a> {
    Service::new(run.env, lines).with_table(run.table)
}

/// What there is, how large, whose, and whether it is there.
fn list(run: &Run<'_>, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut lines = Lines { err, stop: None };
    let service = service(run, &mut lines);
    let cache = assets::cache_dir(run.env).map_or_else(
        || format!("no folder: set {}", assets::CACHE_ENV),
        |d| d.display().to_string(),
    );
    let mut text = format!(
        "The files from outside that larmorx's programs need. Each program fetches its own at the first use;\n\
         `{prog} fetch all` brings them all now, `{prog} fetch <family or set> ...` some of them.\n\
         They are kept in {cache} ({}).\n\n",
        assets::CACHE_ENV,
        prog = run.prog,
    );
    let row = |a: &str, b: &str, c: &str, d: &str, e: &str| {
        format!("{a:<24} {b:<12} {c:>9} {d:>9}  {e}\n")
    };
    text += &row("Set", "Family", "Size", "Download", "There");
    let (mut bytes, mut travel, mut complete) = (0, 0, 0);
    for s in run.table {
        let (n, of) = (service.count(s), s.files.len());
        let mut there = match n {
            0 => "no".to_owned(),
            _ if n == of => "yes".to_owned(),
            _ => format!("{n} of {of} files"),
        };
        if let (Some(_), Some(i)) = (service.installed_whole(s), s.installed) {
            there += &format!("; in {}: yes", i.env);
        }
        bytes += s.bytes();
        travel += s.download_bytes();
        complete += usize::from(n == of);
        text += &row(
            s.name,
            s.family,
            &size(s.bytes()),
            &size(s.download_bytes()),
            &there,
        );
        text += &format!("    {}\n    owner: {}\n", s.what, s.owner);
        text += &format!("    licence: {}\n", s.licences().join("; "));
    }
    let there = format!("{complete} of {} sets", run.table.len());
    text += &row("all", "", &size(bytes), &size(travel), &there);
    if assets::offline(run.env) {
        text += &format!("\n{} is set: nothing is fetched.\n", assets::OFFLINE_ENV);
    }
    u8::from(out.write_all(text.as_bytes()).is_err())
}

/// Fetches the sets, each whether or not another failed; prints the folders that hold them.
fn fetch_sets(
    run: &Run<'_>,
    sets: &[&Set],
    copy: Option<&str>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let mut lines = Lines {
        err,
        stop: run.stop,
    };
    let mut folders: Vec<PathBuf> = Vec::new();
    let mut failed = 0;
    if sets.len() > 1 {
        service(run, &mut lines).announce(sets);
    }
    for s in sets {
        let mut service = service(run, &mut lines);
        if sets.len() > 1 {
            service = service.announced();
        }
        let done = service.fetch_from(s, copy);
        match done {
            Ok(folder) if folders.contains(&folder) => {}
            Ok(folder) => folders.push(folder),
            Err(e) if e.stopped => {
                let _ = writeln!(
                    lines.err,
                    "larmorx: stopped; the same command goes on where it ended"
                );
                return EXIT_STOPPED;
            }
            Err(e) => {
                failed += 1;
                let _ = match sets.len() {
                    1 => writeln!(lines.err, "error: {e}"),
                    _ => writeln!(lines.err, "error: {}: {e}", s.name),
                };
            }
        }
    }
    for f in folders {
        let _ = writeln!(out, "{}", f.display());
    }
    u8::from(failed > 0)
}

/// Checks what is there. A damaged file is an error; one that is not there only when its set was `named`.
fn check_sets(
    run: &Run<'_>,
    sets: &[&Set],
    named: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let mut lines = Lines { err, stop: None };
    let mut wrong = false;
    let mut text = String::new();
    for s in sets {
        let states = match service(run, &mut lines).check(s) {
            Ok(states) => states,
            Err(e) => {
                let _ = writeln!(lines.err, "error: {e}");
                return 1;
            }
        };
        let count = |wanted: fn(&State) -> bool| states.iter().filter(|(_, s)| wanted(s)).count();
        let right = count(|s| *s == State::Right);
        let absent = count(|s| *s == State::Absent);
        let damaged = states.len() - right - absent;
        text += &format!("{}: ", s.name);
        text += &match (right, absent, damaged) {
            (1, 0, 0) => "right (1 file)\n".to_owned(),
            (_, 0, 0) => format!("right ({right} files)\n"),
            (0, _, 0) => "not there\n".to_owned(),
            _ => format!("{right} right, {absent} not there, {damaged} damaged\n"),
        };
        for (f, s) in &states {
            if let State::Damaged(why) = s {
                text += &format!("  damaged: {}: {why}\n", f.path);
            }
        }
        if damaged > 0 {
            text += &format!(
                "  `{} fetch {}` fetches what is damaged again\n",
                run.prog, s.name
            );
        }
        wrong |= damaged > 0 || (named && absent > 0);
    }
    u8::from(out.write_all(text.as_bytes()).is_err() || wrong)
}

/// The run of the command line: the process's environment, the library's table.
pub(crate) fn main(
    prog: &str,
    args: &[String],
    stop: Option<&(dyn Fn() -> bool + Sync)>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let given = Run {
        prog,
        env: &|n| std::env::var_os(n),
        table: TABLE,
        stop,
    };
    run(args, &given, out, err)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::ffi::OsString;
    use std::path::Path;

    use larmorx_core::assets::table::{FSL_STANDARD, Installed};
    use larmorx_core::assets::{File, Source, sha256};

    use super::*;

    const fn text(
        path: &'static str,
        bytes: u64,
        sha256: &'static str,
        text: &'static str,
        licence: Option<&'static str>,
    ) -> File {
        File {
            path,
            bytes,
            sha256,
            source: Source::Text(text),
            licence,
        }
    }

    const A: &str = "87428fc522803d31065e7bce3cf03fe475096631e5e07bbd7a0fde60c4cf25c7";
    const B: &str = "0263829989b6fd954f72baaf2fc64bc2e2f01d692d4de72986ea808f6e99813f";

    /// Files that come from the table itself, and one from an address that nobody has.
    const FILES: &[Set] = &[
        Set {
            name: "one-things",
            family: "one",
            what: "the things of one",
            owner: "somebody",
            licence: "free",
            folder: "one-1.0",
            installed: Some(Installed {
                env: "ONE_HOME",
                below: "",
                exact: false,
            }),
            files: &[
                text("a", 2, A, "a\n", None),
                text("deep/b", 2, B, "b\n", Some("its own")),
            ],
        },
        Set {
            name: "one-more",
            family: "one",
            what: "more things of one",
            owner: "somebody",
            licence: "free",
            folder: "one-1.0",
            installed: None,
            files: &[text("c", 2, A, "a\n", None)],
        },
        Set {
            name: "two-away",
            family: "two",
            what: "a thing of two",
            owner: "nobody",
            licence: "unknown",
            folder: "two",
            installed: None,
            files: &[File {
                path: "x",
                bytes: 1_500_000,
                sha256: A,
                source: Source::Url("https://nobody.invalid/x"),
                licence: None,
            }],
        },
    ];

    fn call(words: &[&str], vars: &[(&str, &Path)], table: &[Set]) -> (u8, String, String) {
        let vars: HashMap<&str, OsString> = vars.iter().map(|(k, v)| (*k, (*v).into())).collect();
        let args: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
        let given = Run {
            prog: "lx",
            env: &|n| vars.get(n).cloned(),
            table,
            stop: None,
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(&args, &given, &mut out, &mut err);
        let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
        (code, text(out), text(err))
    }

    #[test]
    fn the_list_the_fetch_and_the_check() {
        assert_eq!((sha256(b"a\n").as_str(), sha256(b"b\n").as_str()), (A, B));
        let tmp = tempfile::tempdir().unwrap();
        let (cache, home) = (tmp.path().join("c"), tmp.path().join("h"));
        let off = Path::new("1");
        let vars = [
            (assets::CACHE_ENV, cache.as_path()),
            ("ONE_HOME", home.as_path()),
            (assets::OFFLINE_ENV, off),
        ];
        let go = |words: &[&str]| call(words, &vars, FILES);
        let (code, out, err) = go(&[]);
        assert_eq!((code, err.as_str()), (0, ""));
        for line in [
            format!("They are kept in {} (LARMORX_DATA_DIR).", cache.display()),
            "Set                      Family            Size  Download  There".to_owned(),
            "one-things               one            4 bytes   0 bytes  no".to_owned(),
            "    licence: free; its own".to_owned(),
            "two-away                 two             1.5 MB    1.5 MB  no".to_owned(),
            "all                                      1.5 MB    1.5 MB  0 of 3 sets".to_owned(),
            "LARMORX_OFFLINE is set: nothing is fetched.".to_owned(),
        ] {
            assert!(out.lines().any(|l| l == line), "{line}\n{out}");
        }
        // nothing there: no error, but where it is asked for by name
        assert_eq!(go(&["--check"]).0, 0);
        assert_eq!(
            go(&["--check", "one-more"]),
            (1, "one-more: not there\n".to_owned(), String::new())
        );
        // a family: both sets, whose folder is said once
        let (code, out, err) = go(&["one"]);
        assert_eq!(
            (code, out),
            (0, format!("{}\n", cache.join("one-1.0").display())),
            "{err}"
        );
        assert_eq!(
            std::fs::read(cache.join("one-1.0").join("deep").join("b")).unwrap(),
            b"b\n"
        );
        assert_eq!(go(&["one"]).2, "");
        assert_eq!(
            go(&["--check", "one"]).1,
            "one-things: right (2 files)\none-more: right (1 file)\n"
        );
        // what is damaged, though of the right size; and fetched again
        std::fs::write(cache.join("one-1.0").join("a"), "z\n").unwrap();
        let (code, out, _) = go(&["--check"]);
        assert_eq!(code, 1);
        for text in [
            "one-things: 1 right, 0 not there, 1 damaged\n  damaged: a: its SHA-256 is ",
            "  `lx fetch one-things` fetches what is damaged again\n",
            "two-away: not there\n",
        ] {
            assert!(out.contains(text), "{out}");
        }
        assert_eq!(go(&["one-things"]).0, 0);
        assert_eq!(go(&["--check", "one-things"]).0, 0);
        // one that cannot be had does not keep the others from coming
        std::fs::remove_dir_all(&cache).unwrap();
        std::fs::create_dir_all(home.join("deep")).unwrap();
        std::fs::write(home.join("a"), "").unwrap();
        std::fs::write(home.join("deep").join("b"), "").unwrap();
        let (code, out, err) = go(&["all"]);
        assert_eq!(
            (code, out),
            (1, format!("{}\n", cache.join("one-1.0").display()))
        );
        assert!(
            err.contains("error: two-away: LARMORX_OFFLINE is set"),
            "{err}"
        );
        std::fs::remove_file(cache.join("one-1.0").join("a")).unwrap();
        let (_, out, _) = go(&[]);
        assert!(out.contains("  1 of 2 files; in ONE_HOME: yes\n"), "{out}");
        assert!(out.contains("  1 of 3 sets\n"), "{out}");
    }

    #[test]
    fn wrong_words_and_fsl_s_package() {
        let tmp = tempfile::tempdir().unwrap();
        let vars = [(assets::CACHE_ENV, tmp.path())];
        let (code, out, err) = call(&["nosuch"], &vars, FILES);
        assert_eq!((code, out.as_str()), (EXIT_USAGE, ""));
        assert!(
            err.starts_with(
                "error: nothing to fetch is named 'nosuch': all, one, one-things, one-more, two"
            ),
            "{err}"
        );
        let (code, _, err) = call(&["--all"], &vars, FILES);
        assert_eq!(code, EXIT_USAGE);
        assert!(
            err.starts_with("error: unknown option '--all'\n\nUsage: lx fetch"),
            "{err}"
        );
        let (code, out, _) = call(&["one", "--help"], &vars, FILES);
        assert!(code == 0 && out.starts_with("Usage: lx fetch"));
        // a file that is not FSL's package: refused by its size, nothing kept
        let bad = tmp.path().join("not-the-package.tar.bz2");
        std::fs::write(&bad, b"not FSL's package").unwrap();
        let words = ["fsl-standard", bad.to_str().unwrap()];
        let (code, out, err) = call(&words, &vars, &[FSL_STANDARD]);
        assert_eq!((code, out.as_str()), (1, ""), "{err}");
        assert!(
            err.contains("not FSL's fsl-data_standard-2208.0-0"),
            "{err}"
        );
        assert!(!tmp.path().join("fsl").exists());
        // the variable that names it, too
        let vars = [vars[0], ("LARMORX_FSL_DATA_PACKAGE", bad.as_path())];
        let (code, _, err) = call(&["fsl"], &vars, &[FSL_STANDARD]);
        assert!(
            code == 1 && err.contains("not FSL's fsl-data_standard-2208.0-0"),
            "{err}"
        );
        // without a home folder there is no cache
        let (code, _, err) = call(&["one"], &[], FILES);
        assert!(code == 1 && err.contains("set LARMORX_DATA_DIR"), "{err}");
        assert!(
            call(&[], &[], FILES)
                .1
                .contains("They are kept in no folder: set LARMORX_DATA_DIR")
        );
    }

    #[test]
    fn a_stop_from_the_keyboard() {
        // (a server that hangs up on everybody)
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/x", listener.local_addr().unwrap());
        std::thread::spawn(move || listener.incoming().for_each(drop));
        let file = File {
            source: Source::Url(Box::leak(url.into_boxed_str())),
            ..FILES[2].files[0]
        };
        let table = [Set {
            files: Box::leak(Box::new([file])),
            ..FILES[2]
        }];
        let tmp = tempfile::tempdir().unwrap();
        let cache = tmp.path().as_os_str().to_owned();
        let given = Run {
            prog: "lx",
            env: &|n| (n == assets::CACHE_ENV).then(|| cache.clone()),
            table: &table,
            stop: Some(&|| true),
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(&["two".to_owned()], &given, &mut out, &mut err);
        assert_eq!((code, out.len()), (EXIT_STOPPED, 0));
        assert!(
            String::from_utf8(err)
                .unwrap()
                .contains("goes on where it ended")
        );
    }
}
