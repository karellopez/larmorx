// SPDX-License-Identifier: Apache-2.0
//! The command line (`specs/mris_ca_label.md` §1): the options, their messages, what ends the program at once.

use larmorx_core::defects::{FS_1689, FS_1695};
use larmorx_fs_core::Process;
use larmorx_fs_core::clib;
use larmorx_fs_core::files::has_folder;
use larmorx_fs_core::labels::label::Label;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::process::codes;

use super::program::{NAME, fatal, refused, with};
use crate::em::cli::f;
use crate::em::program::{End, file_name};
use crate::mgh::Place;

/// The program's options.
pub struct Settings {
    pub names: Vec<Vec<u8>>,
    pub subjects: Option<Vec<u8>>,
    pub aseg: Option<Mri>,
    pub surf_dir: Vec<u8>,
    pub least_area: f32,
    pub original: Vec<u8>,
    /// Whether an annotation that was read is relabelled.
    pub refine: bool,
    pub without_variance: bool,
    pub hops: i32,
    pub filter: i32,
    pub cortex: Option<Label>,
    /// `-v`: the vertex told of.
    pub watched: Option<i32>,
    pub snapshots: Option<(i32, Vec<u8>)>,
    pub given: Option<Vec<u8>>,
    pub shares: Option<Vec<u8>>,
    /// Whether an option wrote on standard error.
    pub spoken: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            names: Vec::new(),
            subjects: None,
            aseg: None,
            surf_dir: b"surf".to_vec(),
            least_area: 0.1,
            original: b"smoothwm".to_vec(),
            refine: false,
            without_variance: false,
            hops: 2,
            filter: 10,
            cortex: None,
            watched: None,
            snapshots: None,
            given: None,
            shares: None,
            spoken: false,
        }
    }
}

/// `EINVAL`.
const INVALID: i32 = 22;

/// Whether a label's file is there, with `.label` added to a name that has it not.
fn label_there(name: &[u8]) -> bool {
    let exists = |n: &[u8]| larmorx_fs_core::files::file_exists(n);
    exists(name) || exists(&[name, b".label"].concat())
}

/// What the command line asks for.
pub enum Parsed {
    Help,
    /// `-ml-annot <atlas> <order> <annotation>`.
    Likeliest([Vec<u8>; 3]),
    Run(Box<Settings>),
}

/// How many arguments an option takes.
fn values_of(name: &str) -> Option<usize> {
    Some(match name {
        "ML-ANNOT" => 3,
        "SDIR" | "ASEG" | "SURF_DIR" | "MINAREA" | "ORIG" | "NBRS" | "SEED" => 1,
        "LONG" | "NOVAR" => 0,
        n => match n.as_bytes().first() {
            Some(b'F' | b'L' | b'T' | b'V' | b'R' | b'P') => 1,
            Some(b'W') => 2,
            _ => return None,
        },
    })
}

/// Reads the options and the names after them. `argv[0]` is the program's name.
pub fn parse(p: &mut Process, argv: &[Vec<u8>], place: &Place) -> Result<Parsed, End> {
    let mut s = Settings::default();
    let mut at = 1;
    while argv.get(at).is_some_and(|a| a.first() == Some(&b'-')) {
        let given = &argv[at];
        let name = String::from_utf8_lossy(&given[1..]).to_ascii_uppercase();
        if name == "-VERSION" {
            p.put_err(format!("{}\n", larmorx_fs_core::version::VERSION).as_bytes());
            return Err(End::Status(1));
        }
        let first = name.as_bytes().first().copied().unwrap_or(0);
        if name == "-HELP" || name == "-USAGE" || matches!(first, b'H' | b'U') {
            return Ok(Parsed::Help);
        }
        let Some(count) = values_of(&name) else {
            p.put_err(&with("unknown option ", given, "\n"));
            return Err(End::Status(1));
        };
        let values = &argv[(at + 1).min(argv.len())..(at + 1 + count).min(argv.len())];
        if name == "ML-ANNOT" {
            if values.len() < 3 {
                p.put_out(b"ERROR: -ml-annot requires 3 args: gcs icoorder outannot\n");
                return Err(End::Status(1));
            }
            let mut all = values.to_vec();
            let (c, b, a) = (all.pop(), all.pop(), all.pop());
            if let (Some(a), Some(b), Some(c)) = (a, b, c) {
                return Ok(Parsed::Likeliest([a, b, c]));
            }
        }
        if values.len() < count {
            return missing(p, given, &name);
        }
        option(p, &mut s, &name, values, place)?;
        at += 1 + count;
    }
    s.names = argv[at.min(argv.len())..].to_vec();
    Ok(Parsed::Run(Box::new(s)))
}

/// FS-1689: an option without its value. FreeSurfer says `(null)` for one that only keeps its value, and the help follows, as
/// no name comes after it; the others crash it.
fn missing(p: &mut Process, given: &[u8], name: &str) -> Result<Parsed, End> {
    let text = [NAME, b": the option ", given, b" needs its value after it"].concat();
    let text = String::from_utf8_lossy(&text);
    let kept = match name {
        "SURF_DIR" => Some("using (null) instead of surf for subdirectory search\n"),
        "ORIG" => Some("using (null) as original surface\n"),
        n if n.starts_with('R') => Some("reading precomputed parcellation from (null)...\n"),
        n if n.starts_with('P') => Some("saving vertex label probability to (null)...\n"),
        _ => None,
    };
    if let Some(told) = kept.filter(|_| p.mode().reproduce()) {
        p.note(&FS_1689, text);
        p.put_out(told.as_bytes());
        return Ok(Parsed::Help);
    }
    Err(refused(p, &FS_1689, codes::BAD_PARM, &text))
}

fn option(
    p: &mut Process,
    s: &mut Settings,
    name: &str,
    values: &[Vec<u8>],
    place: &Place,
) -> Result<(), End> {
    let one = values.first().cloned().unwrap_or_default();
    let whole = || clib::atoi(&one);
    let told = match name {
        "SDIR" => {
            s.subjects = Some(one.clone());
            with("using ", &one, " as subjects directory\n")
        }
        "ASEG" => {
            let volume = p.mri_read(
                &file_name(&one, place),
                larmorx_fs_core::io::ftype::UNKNOWN,
                true,
            )?;
            let Some(volume) = volume else {
                return Err(fatal(
                    p,
                    codes::BAD_FILE,
                    &with("mris_ca_label: could not open ", &one, ""),
                ));
            };
            s.aseg = Some(volume);
            with("using ", &one, " aseg volume to correct midline\n")
        }
        "SURF_DIR" => {
            s.surf_dir = one.clone();
            with("using ", &one, " instead of surf for subdirectory search\n")
        }
        "MINAREA" => {
            s.least_area = clib::atof(&one) as f32;
            let told = format!(
                "setting minimum area threshold for connectivity to {}\n",
                f("%2.2f", f64::from(s.least_area))
            );
            if !(0.0..=1.0).contains(&s.least_area) {
                p.put_out(told.as_bytes());
                let text = b"mris_ca_label: MIN_AREA_PCT must be in [0,1]\n";
                return Err(fatal(p, codes::BAD_PARM, text));
            }
            told.into_bytes()
        }
        "ORIG" => {
            s.original = one.clone();
            with("using ", &one, " as original surface\n")
        }
        "LONG" => {
            s.refine = true;
            b"will refine the initial labeling read-in from -R \n".to_vec()
        }
        "NOVAR" => {
            s.without_variance = true;
            b"setting all covariance matrices to the identity...\n".to_vec()
        }
        "NBRS" => {
            s.hops = whole();
            s.spoken = true;
            p.put_err(format!("using neighborhood size={}\n", s.hops).as_bytes());
            return Ok(());
        }
        "SEED" => {
            let seed = clib::atoi(&one);
            s.spoken = true;
            p.set_random_seed(i64::from(seed));
            p.put_err(format!("setting seed for random number generator to {seed}\n").as_bytes());
            return Ok(());
        }
        _ => match name.as_bytes()[0] {
            b'F' => {
                s.filter = whole();
                format!(
                    "applying mode filter {} times before writing...\n",
                    s.filter
                )
                .into_bytes()
            }
            b'L' => {
                let file = file_name(&one, place);
                if !s.spoken && !label_there(&file) {
                    // (the C library's `perror`, the first to write on standard error, leaves another `errno`)
                    let e = larmorx_fs_core::io::CFile::open(&file, b"r")
                        .err()
                        .unwrap_or(2);
                    p.put_err(format!("{}\n", clib::strerror(e)).as_bytes());
                    p.errno = INVALID;
                    let text = with("mris_ca_label: could not open label file ", &file, "");
                    p.error_printf(codes::NO_FILE, &text);
                    p.errno = INVALID;
                    return Err(fatal(p, codes::NO_FILE, b""));
                }
                let label = p.label_read(None, &file)?;
                let Some(label) = label else {
                    return Err(fatal(p, codes::NO_FILE, b""));
                };
                s.cortex = Some(label);
                return Ok(());
            }
            b'T' => {
                // (a name without a folder is one of FreeSurfer's own tables, in its home)
                let table = if has_folder(&one) {
                    file_name(&one, place)
                } else {
                    one.clone()
                };
                if p.read_named_annotation_table(&table) != 0 {
                    let text = with(
                        "mris_ca_label: could not read annotation file ",
                        &one,
                        "...\n",
                    );
                    return Err(fatal(p, codes::BAD_FILE, &text));
                }
                return Ok(());
            }
            b'V' => {
                s.watched = Some(whole());
                format!("printing diagnostic information about vertex {}\n", whole()).into_bytes()
            }
            b'W' => {
                let every = whole();
                s.snapshots = Some((every, values[1].clone()));
                let mut text =
                    format!("writing out snapshots of gibbs process every {every} iterations to ")
                        .into_bytes();
                text.extend_from_slice(&values[1]);
                text.push(b'\n');
                text
            }
            b'R' => {
                s.given = Some(one.clone());
                with("reading precomputed parcellation from ", &one, "...\n")
            }
            _ => {
                s.shares = Some(one.clone());
                with("saving vertex label probability to ", &one, "...\n")
            }
        },
    };
    p.put_out(&told);
    Ok(())
}

/// The order of an icosahedron as `-ml-annot` is given it (FS-1695).
pub fn order(p: &mut Process, text: &[u8]) -> Result<i32, End> {
    let digits = text
        .strip_prefix(b"-")
        .or(text.strip_prefix(b"+"))
        .unwrap_or(text);
    if digits.first().is_some_and(u8::is_ascii_digit) {
        return Ok(clib::atoi(text));
    }
    p.note(&FS_1695, "-ml-annot: an order that is not a number");
    if p.mode().reproduce() {
        return Ok(0);
    }
    Err(fatal(
        p,
        codes::BAD_PARM,
        &with(
            "mris_ca_label: -ml-annot: not an icosahedron's order: ",
            text,
            "",
        ),
    ))
}
