// SPDX-License-Identifier: Apache-2.0
//! The command line (`specs/rca-surfreg.md` §2).

use larmorx_core::defects::{FS_2510, FS_2511};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::{Process, Stop, system};

use crate::experts::Experts;
use crate::frame::{LogName, line, refuse, there};
use crate::shell::{whole, why};

/// The folding atlas's file, without its hemisphere.
pub(super) const ATLAS: &[u8] = b"folding.atlas.acfb40.noaparc.i12.2016-08-02.tif";

#[derive(Default)]
pub(super) struct Options {
    pub subject: Option<Vec<u8>>,
    pub subjects: Option<Vec<u8>>,
    pub threads: Option<Vec<u8>>,
    pub atlases: Option<Vec<u8>>,
    pub atlas: Option<Vec<u8>>,
    /// The one hemisphere asked for (the last named).
    pub side: Option<&'static str>,
    pub base: Option<Vec<u8>>,
    pub unfold: bool,
    pub josa: bool,
    pub experts: Option<Experts>,
    pub dry: bool,
    pub force: bool,
    pub log: LogName,
}

/// The options, or the end at one that is wrong.
pub(super) fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options::default();
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        let mut value = |p: &mut Process| match rest.next() {
            Some(v) => Ok(v.clone()),
            None => Err(refuse(
                p,
                &[b"ERROR: flag ", flag, b" requires one argument"],
            )),
        };
        match &flag[..] {
            b"--s" | b"-s" => o.subject = Some(value(p)?),
            b"--sd" | b"-sd" | b"--sdir" => o.subjects = Some(value(p)?),
            b"--threads" | b"-threads" => o.threads = Some(value(p)?),
            b"--tif-path" | b"-tif-path" => o.atlases = Some(value(p)?),
            b"--tif-name" | b"-tif-name" => o.atlas = Some(value(p)?),
            b"--lh" | b"-lh" => o.side = Some("lh"),
            b"--rh" | b"-rh" => o.side = Some("rh"),
            b"--long" | b"-long" => o.base = Some(value(p)?),
            b"--usenoneg" | b"-usenoneg" => o.unfold = true,
            b"--josa" | b"-josa" => o.josa = true,
            b"-expert" => {
                let name = value(p)?;
                o.experts = Some(experts(p, &name)?);
            }
            b"--dontrun" | b"-dontrun" => o.dry = true,
            b"--force" => o.force = true,
            b"--no-force" => o.force = false,
            b"--log" => o.log = LogName::Given(value(p)?),
            b"--nolog" | b"--no-log" => o.log = LogName::No,
            // (used by nothing)
            b"--o" | b"--i" | b"--tmp" | b"--tmpdir" => {
                value(p)?;
            }
            b"--cleanup" | b"--nocleanup" => {}
            b"--debug" => {
                p.put_err(b"larmorx: rca-surfreg --debug: the shell's trace of its commands is not given\n");
            }
            _ => {
                line(
                    p,
                    &[&[b"ERROR: Flag ", &flag[..], b" unrecognized."].concat()],
                );
                let words: Vec<&[u8]> = args.iter().map(Vec::as_slice).collect();
                line(p, &words);
                return Err(Stop::Exit(1));
            }
        }
    }
    Ok(o)
}

/// `-expert`: the file read and checked at once.
fn experts(p: &mut Process, name: &[u8]) -> Result<Experts, Stop> {
    if !there(name) {
        line(p, &[&[b"ERROR: cannot find ", name].concat()]);
        return Err(refuse(p, &[b"ERROR:"]));
    }
    match Experts::read(name) {
        Ok(found) if found.doubled() => {
            line(
                p,
                &[&[
                    &b"ERROR: multiple occurrences of a command in expert options file "[..],
                    name,
                ]
                .concat()],
            );
            Err(refuse(p, &[b"ERROR:"]))
        }
        Ok(found) => Ok(found),
        Err(e) => {
            let why = why(&e);
            if p.mode().fix() {
                p.note(&FS_2511, "an error, status 1");
                return Err(refuse(
                    p,
                    &[b"ERROR: cannot read ", name, b": ", why.as_bytes()],
                ));
            }
            p.note(&FS_2511, "the registration without its options");
            let grep = [b"grep: ", name, b": ", why.as_bytes(), b"\n"].concat();
            let here = system::working_directory().unwrap_or_default();
            let full = if whole(name) {
                name.to_vec()
            } else {
                [&here[..], b"/", name].concat()
            };
            let real = std::fs::canonicalize(path_of(&full));
            let full = real.map_or(full, |r| larmorx_fs_core::env::os_bytes(r.as_os_str()));
            let cat = [b"cat: ", &full[..], b": ", why.as_bytes(), b"\n"].concat();
            p.put_err(&[&grep[..], &grep, &cat].concat());
            Ok(Experts::none())
        }
    }
}

/// A count of threads as the programs read one; anything else ends the script before it starts one (FS-2510).
pub(super) fn count(p: &mut Process, given: &[u8]) -> Result<usize, Stop> {
    let text = std::str::from_utf8(given).ok();
    match text.and_then(|t| t.parse::<u16>().ok()) {
        Some(n) if n > 0 => Ok(n.into()),
        _ => {
            p.note(&FS_2510, "an error before anything is started");
            Err(refuse(
                p,
                &[b"ERROR: --threads ", given, b": not a number of threads"],
            ))
        }
    }
}
