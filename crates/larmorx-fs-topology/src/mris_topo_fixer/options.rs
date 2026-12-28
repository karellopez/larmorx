// SPDX-License-Identifier: Apache-2.0
//! The command line (`specs/mris_topo_fixer.md` §1).

use larmorx_core::defects::{FS_1541, FS_1542};
use larmorx_fs_core::clib::{atof, atoi, strtol};
use larmorx_fs_core::process::DIAG_VERBOSE;
use larmorx_fs_core::{Process, Stop};

use crate::mris_fix_topology::options::text;

/// What the options ask for.
#[derive(Clone, Debug)]
pub(crate) struct Options {
    pub original: Vec<u8>,
    pub out: Vec<u8>,
    pub ascii: bool,
    /// The weights of the curvatures and of the volume.
    pub curvature: f64,
    pub volume: f64,
    /// Attempts as a part of a defect's faces; those of the shortest loop as a part of them and how many more.
    pub part: f32,
    pub least: i32,
    pub loop_part: f32,
    pub smooth: i32,
    pub fit: bool,
    /// Which intensity is the brighter: 1 the white matter's, -1 the gray matter's, -2 found out.
    pub contrast: i32,
    /// Patches that cross themselves are left out.
    pub uncrossed: bool,
    pub minimal: bool,
    pub verbose: i32,
    /// Every better patch written.
    pub write: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            original: b"orig".to_vec(),
            out: b"orig_corrected".to_vec(),
            ascii: false,
            curvature: 4.0,
            volume: 1.0,
            part: 0.15,
            least: 10,
            loop_part: 0.4,
            smooth: 0,
            fit: true,
            contrast: -2,
            uncrossed: true,
            minimal: false,
            verbose: 1,
            write: false,
        }
    }
}

/// An option without its value.
fn missing(p: &mut Process, option: &[u8], is_name: bool) -> Stop {
    p.note(&FS_1541, "an option without its value");
    if p.mode().reproduce() && !is_name {
        return Stop::Exit(139);
    }
    p.put_err(&[b"mris_topo_fixer: option ", option, b" needs a value\n"].concat());
    Stop::Exit(1)
}

/// The options, and the words after them: the subject, the hemisphere, one defect's number.
#[allow(clippy::too_many_lines)]
pub(crate) fn parse<'a>(
    p: &mut Process,
    args: &'a [Vec<u8>],
) -> Result<(Options, &'a [Vec<u8>]), Stop> {
    let mut o = Options::default();
    let mut rest = args;
    while let Some((option, after)) = rest.split_first() {
        let Some(name) = option.strip_prefix(b"-") else {
            break;
        };
        rest = after;
        let lower = String::from_utf8_lossy(&name.to_ascii_lowercase()).into_owned();
        let takes = matches!(
            &lower[..],
            "mri"
                | "curv"
                | "qcurv"
                | "unmri"
                | "pct"
                | "nmin"
                | "loop_pct"
                | "smooth"
                | "match"
                | "seed"
                | "orig_name"
                | "out_name"
        ) || (lower.starts_with('v') && !lower.starts_with("verbose"));
        let mut value: &[u8] = b"";
        if takes {
            let Some((v, more)) = after.split_first() else {
                return Err(missing(p, option, lower.ends_with("_name")));
            };
            (value, rest) = (v, more);
        }
        let two = |v: f64| text("%2.2f", v);
        let said = match &lower[..] {
            "-help" | "?" => return Err(Stop::Exit(1)),
            "mgz" => {
                p.put_out(b"INFO: assuming .mgz format\n");
                String::new()
            }
            "fast" => "fast mode on".into(),
            "verbose" => {
                p.gdiag |= DIAG_VERBOSE;
                String::new()
            }
            "write" => {
                o.write = true;
                String::new()
            }
            "verbose_low" => {
                o.verbose = 2;
                "verbose mode on (default+low mode)".into()
            }
            "warnings" => {
                o.verbose = 3;
                "verbose mode on (medium mode): printing warnings".into()
            }
            "errors" => {
                o.verbose = 4;
                "verbose mode on (high mode): exiting when warnings appear".into()
            }
            "mri" => format!("setting l_mri = {}", two(atof(value) as f32 as f64)),
            "qcurv" => format!("setting l_qcurv = {}", two(atof(value) as f32 as f64)),
            "curv" => {
                o.curvature = f64::from(atof(value) as f32);
                format!("setting l_curv = {}", two(o.curvature))
            }
            "unmri" => {
                o.volume = f64::from(atof(value) as f32);
                format!("setting l_unmri = {}", two(o.volume))
            }
            "pct" => {
                o.part = atof(value) as f32;
                format!("setting pct of attempts = {}", two(o.part.into()))
            }
            "nmin" => {
                o.least = atoi(value).max(1);
                format!("setting minimal number of attempts = {}", o.least)
            }
            "loop_pct" => {
                o.loop_part = atof(value) as f32;
                format!("setting loop_pct = {}", two(o.loop_part.into()))
            }
            "smooth" => {
                o.smooth = atoi(value);
                format!("smoothing defect with mode {}", o.smooth)
            }
            "match" => {
                o.fit = atoi(value) != 0;
                format!("matching mode : {} ", i32::from(o.fit))
            }
            "seed" => {
                p.set_random_seed(strtol(value));
                format!(
                    "setting seed for random number genererator to {}",
                    atoi(value)
                )
            }
            "inverted_contrast" => {
                o.contrast = -1;
                "contrast inversion".into()
            }
            "detect_contrast" => {
                o.contrast = -2;
                "automatically detecting contrast inversion".into()
            }
            "usual_contrast" => {
                o.contrast = 1;
                "contrast in right direction".into()
            }
            "asc" => {
                o.ascii = true;
                "writting out surface in asci mode".into()
            }
            "int" => {
                o.uncrossed = false;
                String::new()
            }
            "no_intersection" => {
                o.uncrossed = true;
                "avoiding self-intersecting patches".into()
            }
            "minimal" => {
                o.minimal = true;
                o.least = 1;
                o.part = 0.0;
                "cuting minimal loop only".into()
            }
            "orig_name" => {
                o.original = value.to_vec();
                String::new()
            }
            "out_name" => {
                o.out = value.to_vec();
                String::new()
            }
            _ if takes => {
                p.gdiag_no = atoi(value);
                String::new()
            }
            _ if lower.starts_with('u') => return Err(Stop::Exit(1)),
            _ => String::new(),
        };
        if !said.is_empty() {
            p.put_err(format!("{said}\n").as_bytes());
        }
    }
    Ok((o, rest))
}

/// The subject's and the hemisphere's names, `(null)` for one that is missing.
pub(crate) fn names(p: &mut Process, words: &[Vec<u8>]) -> [Vec<u8>; 2] {
    if words.is_empty() {
        p.note(
            &FS_1542,
            "the missing subject and hemisphere taken as (null)",
        );
    }
    [0, 1].map(|k| {
        words
            .get(k)
            .map_or_else(|| b"(null)".to_vec(), Clone::clone)
    })
}
