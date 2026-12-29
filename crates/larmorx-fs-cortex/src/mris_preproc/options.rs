// SPDX-License-Identifier: Apache-2.0
//! `mris_preproc`'s command line (`specs/mris_preproc.md` §1). Values stay the words given: the script passes them on as they are.

use larmorx_core::defects::{FS_2084, FS_2373, FS_2374};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::{Process, Stop};

use crate::script::{folder_of, last_of};
use crate::speech::{refuse, say, told};

type Name = Option<Vec<u8>>;

/// What of a surface is the subject's map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Area,
    /// The vertices' places in MNI305 space.
    Places,
}

/// A volume and its registration, and the subject the registration names.
#[derive(Clone, Debug)]
pub(crate) struct Volume {
    pub file: Vec<u8>,
    pub registration: Vec<u8>,
    pub subject: Vec<u8>,
}

/// FS-FAST's sessions, as they are asked for.
#[derive(Clone, Debug, Default)]
pub(crate) struct Sessions {
    pub list: Name,
    pub folders: Name,
    pub analysis: Name,
    pub contrast: Name,
    pub offset: bool,
    pub map: Vec<u8>,
}

/// What is made of all the maps, in the order the script asks for it.
pub(crate) const PAIRS: [&str; 4] = [
    "--paired-diff",
    "--paired-diff-norm",
    "--paired-diff-norm1",
    "--paired-diff-norm2",
];

#[derive(Clone, Debug)]
pub(crate) struct Options {
    /// `SUBJECTS_DIR`.
    pub folder: Name,
    pub subjects: Vec<Vec<u8>>,
    pub listed: bool,
    pub grouped: bool,
    pub volumes: Vec<Volume>,
    pub measure: Name,
    pub measures: Name,
    pub surfaces: Vec<u8>,
    /// A label's codes: the nearest vertex' value, never a mean.
    pub codes: bool,
    pub surface: Option<(Vec<u8>, Kind)>,
    pub files: Vec<Vec<u8>>,
    pub format: Name,
    pub sessions: Sessions,
    pub cached: Name,
    pub cache: Name,
    pub cache_only: bool,
    pub update: bool,
    pub source_side: Name,
    pub target_side: Name,
    pub target: Vec<u8>,
    pub source_sphere: Vec<u8>,
    pub target_sphere: Vec<u8>,
    pub jacobian: bool,
    pub no_jacobian: bool,
    pub two_sides: bool,
    pub no_hash: bool,
    pub fwhm: Name,
    pub steps: Name,
    pub source_fwhm: Name,
    pub source_steps: Name,
    pub cortex: bool,
    pub part: Name,
    pub most: Option<[Vec<u8>; 3]>,
    pub mean_along: Option<[Vec<u8>; 3]>,
    pub masked: bool,
    pub etiv: bool,
    pub mean: bool,
    pub spread: bool,
    pub pairs: [bool; 4],
    pub no_prune: bool,
    pub mirrored: bool,
    pub mirrored_only: bool,
    pub out: Name,
    /// The output's name without its ending.
    pub stem: Vec<u8>,
    pub ending: &'static str,
    pub tmp: Name,
    pub cleanup: bool,
    pub log: Name,
    pub logged: bool,
    pub reshape: bool,
    pub noise: bool,
    pub dry: bool,
}

impl Options {
    fn new(p: &Process) -> Options {
        let w = |t: &str| t.as_bytes().to_vec();
        Options {
            folder: p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec),
            subjects: Vec::new(),
            listed: false,
            grouped: false,
            volumes: Vec::new(),
            measure: None,
            measures: None,
            surfaces: w("surf"),
            codes: false,
            surface: None,
            files: Vec::new(),
            format: None,
            sessions: Sessions {
                map: w("ces"),
                ..Sessions::default()
            },
            cached: None,
            cache: None,
            cache_only: false,
            update: false,
            source_side: None,
            target_side: None,
            target: w("fsaverage"),
            source_sphere: w("sphere.reg"),
            target_sphere: w("sphere.reg"),
            jacobian: false,
            no_jacobian: false,
            two_sides: false,
            no_hash: false,
            fwhm: None,
            steps: None,
            source_fwhm: None,
            source_steps: None,
            cortex: true,
            part: None,
            most: None,
            mean_along: None,
            masked: true,
            etiv: false,
            mean: false,
            spread: false,
            pairs: [false; 4],
            no_prune: false,
            mirrored: false,
            mirrored_only: false,
            out: None,
            stem: Vec::new(),
            ending: "mgh",
            tmp: None,
            cleanup: true,
            log: None,
            logged: true,
            reshape: false,
            noise: false,
            dry: false,
        }
    }
}

/// The command line's options, or the end of the script.
pub(crate) fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options::new(p);
    let mut rest = args;
    while let Some((flag, after)) = rest.split_first() {
        let taken = match plain(&mut o, flag) {
            true => 0,
            false => valued(p, &mut o, flag, after)?,
        };
        rest = &after[taken..];
    }
    Ok(o)
}

/// The options that take nothing.
fn plain(o: &mut Options, flag: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(flag) else {
        return false;
    };
    if let Some(k) = PAIRS.iter().position(|x| *x == text) {
        o.pairs[k] = true;
        return true;
    }
    match text {
        "--offset" => (o.sessions.offset, o.sessions.map) = (true, b"h-offset".to_vec()),
        "--cvar" => o.sessions.map = b"cesvar".to_vec(),
        "--jac" => o.jacobian = true,
        "--no-jac" => (o.jacobian, o.no_jacobian) = (false, true),
        "--dual-hemi" => o.two_sides = true,
        "--no-hash" => o.no_hash = true,
        "--cortex-only" | "--smooth-cortex-only" => o.cortex = true,
        "--no-cortex-only" | "--no-smooth-cortex-only" => o.cortex = false,
        "--no-mask-non-cortex" => o.masked = false,
        "--etiv" => o.etiv = true,
        "--mean" => o.mean = true,
        "--std" => o.spread = true,
        "--no-prune" => o.no_prune = true,
        "--xhemi" => o.mirrored = true,
        "--xhemi-only" => (o.mirrored, o.mirrored_only) = (true, true),
        "--mgz" => o.ending = "mgz",
        "--mgh" => o.ending = "mgh",
        "--cleanup" => o.cleanup = true,
        "--nocleanup" => o.cleanup = false,
        "--nolog" => o.logged = false,
        "--reshape" => o.reshape = true,
        "--synth" => o.noise = true,
        "--dontrun" => o.dry = true,
        // (tcsh's own echo of every line: not the script's behaviour)
        "--debug" => {}
        _ => return false,
    }
    true
}

/// The options with values: how many words they took.
fn valued(p: &mut Process, o: &mut Options, flag: &[u8], after: &[Vec<u8>]) -> Result<usize, Stop> {
    let text = std::str::from_utf8(flag).unwrap_or_default();
    let (many, said) = match text {
        "--iv" | "--ivp" => (2, "two arguments"),
        "--projfrac-max" | "--projfrac-avg" => (3, "three arguments"),
        "--s" | "--subject" | "--f" | "--fsgd" | "--qdec" | "--qdec-long" | "--meas"
        | "--measdir" | "--surfdir" | "--label" | "--area" | "--tal-xyz" | "--is" | "--isp"
        | "--srcfmt" | "--sf" | "--df" | "--sd" | "--analysis" | "--a" | "--contrast" | "--c"
        | "--map" | "--cache-in" | "--hemi" | "--srchemi" | "--trghemi" | "--target"
        | "--surfreg" | "--srcsurfreg" | "--trgsurfreg" | "--fwhm" | "--fwhm-targ" | "--niters"
        | "--niters-targ" | "--fwhm-src" | "--niters-src" | "--projfrac" | "--o" | "--out"
        | "--cache-out" | "--cache-out-only" | "--cache-out-update" | "--tmpdir" | "--log"
        | "--SUBJECTS_DIR" => (1, "one argument"),
        _ => {
            return Err(refuse(p, &[b"ERROR: flag ", flag, b" not recognized"]));
        }
    };
    let Some(given) = after.get(..many) else {
        return Err(refuse(
            p,
            &[b"ERROR: flag ", flag, b" requires ", said.as_bytes()],
        ));
    };
    let v = given[0].clone();
    match text {
        "--s" | "--subject" => o.subjects.push(v),
        "--f" => {
            let words = subjects_of(p, &v, List::Words)?;
            o.subjects.extend(words);
            o.listed = true;
        }
        "--fsgd" | "--qdec" | "--qdec-long" => {
            let kind = match text {
                "--fsgd" => List::Group,
                "--qdec" => List::Table,
                _ => List::Long,
            };
            let words = subjects_of(p, &v, kind)?;
            o.subjects.extend(words);
            o.grouped = true;
        }
        "--meas" => (o.measure, o.format) = (Some(v), Some(b"curv".to_vec())),
        "--measdir" => o.measures = Some(v),
        "--surfdir" => o.surfaces = v,
        "--label" => {
            (o.measure, o.measures, o.format) = (Some(v), Some(b"label".to_vec()), None);
            (o.codes, o.jacobian) = (true, false);
        }
        "--area" => (o.surface, o.jacobian) = (Some((v, Kind::Area)), true),
        "--tal-xyz" => o.surface = Some((v, Kind::Places)),
        "--is" | "--isp" => {
            there(p, &v)?;
            o.files.push(v);
        }
        "--iv" | "--ivp" => {
            let registration = given[1].clone();
            there(p, &v)?;
            there(p, &registration)?;
            let named = named_by(p, &registration);
            o.volumes.push(Volume {
                file: v,
                registration,
                subject: named.join(&b' '),
            });
            o.subjects.extend(named);
        }
        "--srcfmt" => o.format = Some(v),
        "--sf" => o.sessions.list = Some(v),
        "--df" | "--sd" => {
            if !path_of(&v).exists() {
                return Err(refuse(p, &[b"ERROR: cannot find SessDirFile ", &v]));
            }
            o.sessions.folders = Some(v);
        }
        "--analysis" | "--a" => o.sessions.analysis = Some(v),
        "--contrast" | "--c" => o.sessions.contrast = Some(v),
        "--map" => o.sessions.map = v,
        "--cache-in" => o.cached = Some(v),
        "--hemi" => (o.source_side, o.target_side) = (Some(v.clone()), Some(v)),
        "--srchemi" => o.source_side = Some(v),
        "--trghemi" => o.target_side = Some(v),
        "--target" => {
            if !v.starts_with(b"fsaverage") {
                o.source_sphere = [&v[..], b".sphere.reg"].concat();
            }
            o.target = v;
        }
        "--surfreg" => (o.source_sphere, o.target_sphere) = (v.clone(), v),
        "--srcsurfreg" => o.source_sphere = v,
        "--trgsurfreg" => o.target_sphere = v,
        "--fwhm" | "--fwhm-targ" => o.fwhm = Some(v),
        "--niters" | "--niters-targ" => o.steps = Some(v),
        "--fwhm-src" => o.source_fwhm = Some(v),
        "--niters-src" => o.source_steps = Some(v),
        "--projfrac" => o.part = Some(v),
        "--projfrac-max" => o.most = Some([v, given[1].clone(), given[2].clone()]),
        "--projfrac-avg" => o.mean_along = Some([v, given[1].clone(), given[2].clone()]),
        "--o" | "--out" => {
            o.stem = stem_of(p, &v)?;
            o.out = Some(v);
        }
        "--cache-out" => o.cache = Some(v),
        "--cache-out-only" => {
            say(p, &[b"tmpdir ", &v]);
            (o.tmp, o.cache_only) = (Some(v), true);
        }
        "--cache-out-update" => {
            let own = format!("/tmp.mris_preproc.{}", std::process::id());
            let own = [&v[..], own.as_bytes()].concat();
            say(p, &[b"tmpdir ", &own]);
            (o.tmp, o.cache_only, o.update) = (Some(own), true, true);
        }
        "--tmpdir" => o.tmp = Some(v),
        "--log" => o.log = Some(v),
        _ => o.folder = Some(v),
    }
    Ok(many)
}

/// A file that must be there.
fn there(p: &mut Process, name: &[u8]) -> Result<(), Stop> {
    if path_of(name).exists() {
        return Ok(());
    }
    Err(refuse(p, &[b"ERROR: cannot find ", name]))
}

/// The endings of an output (`fname2stem`'s): its name without one.
fn stem_of(p: &mut Process, name: &[u8]) -> Result<Vec<u8>, Stop> {
    const ENDINGS: [&str; 9] = [
        "mgh", "mgz", "nii", "nii.gz", "img", "bhdr", "annot", "m3z", "gii",
    ];
    let (folder, own) = (folder_of(name), last_of(name));
    let root = folder == b"/";
    if root {
        let corrected = "a name in the root folder taken";
        if told(p, &FS_2084, "the shell's error", corrected) {
            p.put_err(b"Division by 0.\n");
            return Err(refuse(
                p,
                &[b"ERROR: format for ", name, b" not recognized"],
            ));
        }
    }
    let stem = ENDINGS.iter().find_map(|e| {
        let stem = own.strip_suffix(e.as_bytes())?.strip_suffix(b".")?;
        (!stem.is_empty()).then_some(stem)
    });
    match stem {
        Some(stem) if folder == b"." => Ok(stem.to_vec()),
        Some(stem) if root => Ok([b"/", stem].concat()),
        Some(stem) => Ok([&folder[..], b"/", stem].concat()),
        None => Err(refuse(
            p,
            &[b"ERROR: format for ", name, b" not recognized"],
        )),
    }
}

/// How a file lists subjects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum List {
    /// Every word.
    Words,
    /// A group's descriptor: the word after `Input`.
    Group,
    /// A table: its first column.
    Table,
    /// A table of time points and their bases.
    Long,
}

fn words(line: &[u8]) -> impl Iterator<Item = &[u8]> {
    line.split(|c| b" \t\n".contains(c))
        .filter(|w| !w.is_empty())
}

/// The subjects a file lists.
fn subjects_of(p: &mut Process, name: &[u8], kind: List) -> Result<Vec<Vec<u8>>, Stop> {
    there(p, name)?;
    let mut text = std::fs::read(path_of(name)).unwrap_or_default();
    let tables = matches!(kind, List::Table | List::Long);
    if text.contains(&b'\r')
        && (tables
            || !told(
                p,
                &FS_2373,
                "carriage returns kept in the names",
                "carriage returns end a line",
            ))
    {
        text.iter_mut()
            .filter(|c| **c == b'\r')
            .for_each(|c| *c = b'\n');
    }
    if kind == List::Words {
        return Ok(words(&text).map(<[u8]>::to_vec).collect());
    }
    let of = |line: &[u8]| {
        let mut words = words(line);
        let first = words.next()?;
        let second = words.next().unwrap_or_default();
        match kind {
            List::Group => (first == b"Input" && !second.is_empty()).then(|| second.to_vec()),
            _ if first == b"fsid" || first.starts_with(b"#") => None,
            List::Long => Some([first, b".long.", second].concat()),
            _ => Some(first.to_vec()),
        }
    };
    Ok(text.split(|&c| c == b'\n').filter_map(of).collect())
}

/// The subject a registration names (`reg2subject`): the words of a `register.dat`'s first line; of an array (a name that ends in
/// `.lta`) the word after `subject`.
pub(crate) fn named_by(p: &mut Process, name: &[u8]) -> Vec<Vec<u8>> {
    let text = std::fs::read(path_of(name)).unwrap_or_default();
    let first = |text: &[u8]| {
        let line = text.split(|&c| c == b'\n').next().unwrap_or_default();
        words(line).map(<[u8]>::to_vec).collect()
    };
    let array = name.len() > 4 && name[name.len() - 4..].eq_ignore_ascii_case(b".lta");
    if !array {
        return first(&text);
    }
    let mut lines = text.split(|&c| c == b'\n');
    let begins = lines.find(|l| words(l).next().is_some_and(|w| !w.starts_with(b"#")));
    if begins.is_some_and(|l| words(l).next() == Some(b"subject"))
        && told(
            p,
            &FS_2374,
            "the words of its first line, after a crash",
            "the subject it names",
        )
    {
        p.put_err(b"Segmentation fault\n");
        return first(&text);
    }
    text.split(|&c| c == b'\n')
        .filter_map(|l| {
            let mut words = words(l);
            (words.next()? == b"subject").then(|| words.next().unwrap_or_default().to_vec())
        })
        .filter(|w| !w.is_empty())
        .collect()
}
