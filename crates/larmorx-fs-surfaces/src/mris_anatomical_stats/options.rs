// SPDX-License-Identifier: Apache-2.0
//! The command line (`specs/mris_anatomical_stats.md` §1).

use larmorx_core::defects::{FS_1635, FS_1640};
use larmorx_fs_core::clib::{atof, atoi};
use larmorx_fs_core::labels::label::Label;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::version::VERSION;
use larmorx_fs_core::{Process, Stop};

use super::{HELP, PROGRAM};
use crate::mris_curvature::text;
use crate::mris_sphere::options::too_long;

/// FreeSurfer's names have room for this many bytes.
pub(super) const ROOM: usize = 1024;

/// What the options ask for.
#[derive(Clone, Debug)]
pub(super) struct Options {
    /// The log, the smoothing of the thickness, no head in the log.
    pub log: Option<Vec<u8>>,
    pub smooth: i32,
    pub headless: bool,
    /// The surfaces the volume is measured between.
    pub white: Option<Vec<u8>>,
    pub pial: Option<Vec<u8>>,
    pub subjects: Option<Vec<u8>>,
    pub compressed: bool,
    /// The cortex, whose vertices the table's head measures.
    pub cortex: Option<Label>,
    pub check: bool,
    pub global: bool,
    /// Each vertex has a volume of its own.
    pub prisms: bool,
    pub thickness: Option<Vec<u8>>,
    pub label: Option<Vec<u8>>,
    pub volume: Option<Vec<u8>>,
    pub histogram: Option<Vec<u8>>,
    pub annotation: Option<Vec<u8>>,
    pub colours: Option<Vec<u8>>,
    /// Only thicknesses from the first to the second.
    pub range: Option<[f32; 2]>,
    pub tabular: bool,
    pub table: Option<Vec<u8>>,
}

impl Default for Options {
    fn default() -> Options {
        let named = |n: &str| Some(n.as_bytes().to_vec());
        Options {
            log: None,
            smooth: 0,
            headless: false,
            white: named("white"),
            pial: named("pial"),
            subjects: None,
            compressed: true,
            cortex: None,
            check: false,
            global: true,
            prisms: true,
            thickness: named("thickness"),
            label: None,
            volume: named("T1"),
            histogram: None,
            annotation: None,
            colours: None,
            range: None,
            tabular: false,
            table: None,
        }
    }
}

/// A name, or what C prints for none.
pub(super) fn shown(name: &Option<Vec<u8>>) -> &[u8] {
    name.as_deref().unwrap_or(b"(null)")
}

fn help(p: &mut Process) -> Stop {
    p.put_out(HELP);
    Stop::Exit(1)
}

/// The words after the options read so far.
struct Words<'a> {
    rest: &'a [Vec<u8>],
    option: &'a [u8],
}

impl<'a> Words<'a> {
    fn next(&mut self) -> Option<&'a [u8]> {
        let (v, more) = self.rest.split_first()?;
        self.rest = more;
        Some(v)
    }

    /// A name; none at the end of the words.
    fn name(&mut self) -> Option<Vec<u8>> {
        self.next().map(<[u8]>::to_vec)
    }

    /// `N` values FreeSurfer reads without a look whether they are there.
    fn values<const N: usize>(&mut self, p: &mut Process) -> Result<[&'a [u8]; N], Stop> {
        if self.rest.len() >= N {
            let (these, more) = self.rest.split_at(N);
            self.rest = more;
            return Ok(std::array::from_fn(|k| &these[k][..]));
        }
        if p.mode().reproduce() {
            p.note(&FS_1635, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        p.note(&FS_1635, "an error (FreeSurfer crashes)");
        let what: &[u8] = if N == 2 {
            b" needs two values\n"
        } else {
            b" needs a value\n"
        };
        let t = [b"mris_anatomical_stats: option ", self.option, what].concat();
        p.put_err(&t);
        Err(Stop::Exit(1))
    }
}

/// The options and the two or three names after them.
pub(super) fn parse<'a>(
    p: &mut Process,
    args: &'a [Vec<u8>],
) -> Result<(Options, &'a [Vec<u8>]), Stop> {
    let mut o = Options::default();
    let mut w = Words {
        rest: args,
        option: b"",
    };
    while let Some((arg, after)) = w.rest.split_first() {
        let Some(name) = arg.strip_prefix(b"-") else {
            break;
        };
        (w.rest, w.option) = (after, arg);
        let lower = name.to_ascii_lowercase();
        let around = |before: &str, name: &Option<Vec<u8>>, after: &str| {
            [before.as_bytes(), shown(name), after.as_bytes()].concat()
        };
        match &lower[..] {
            b"-help" | b"-usage" => return Err(help(p)),
            b"-version" => {
                p.put_err(format!("{VERSION}\n").as_bytes());
                return Err(Stop::Exit(1));
            }
            b"suffix" => {
                w.next();
                p.put_err(b"warning: the --suffix flag has been removed. Brain volume stats will be computed normally\n");
            }
            b"log" => {
                o.log = w.name();
                p.put_err(&around("outputting results to ", &o.log, "...\n"));
            }
            b"nsmooth" => {
                let [n] = w.values(p)?;
                o.smooth = atoi(n);
                let t = format!("Smooth thickness by {} steps before using it \n", o.smooth);
                p.put_out(t.as_bytes());
            }
            b"noheader" => {
                o.headless = true;
                p.put_out(b"suppressing printing of headers to log file\n");
            }
            b"white" => {
                o.white = w.name();
                p.put_out(&around(
                    "using ",
                    &o.white,
                    " as white matter surface name\n",
                ));
            }
            b"pial" => {
                o.pial = w.name();
                p.put_out(&around("using ", &o.pial, " as pial matter surface name\n"));
            }
            b"sdir" => {
                let [name] = w.values(p)?;
                if name.len() >= ROOM {
                    too_long(p, &FS_1640)?;
                }
                o.subjects = Some(name.to_vec());
                p.put_out(&[b"using  ", name, b" as  SUBJECTS_DIR...\n"].concat());
            }
            b"mgz" => {
                o.compressed = true;
                p.put_out(b"INFO: assuming MGZ format for volumes.\n");
            }
            b"cor" => {
                o.compressed = false;
                p.put_out(b"INFO: assuming COR format for volumes.\n");
            }
            b"cortex" => {
                let [name] = w.values(p)?;
                let Some(label) = p.label_read(None, name)? else {
                    p.error_exit(codes::NO_FILE, b"")?;
                    return Err(Stop::Exit(255));
                };
                o.cortex = Some(label);
                p.put_out(
                    &[
                        b"INFO: using ",
                        name,
                        b" as mask to calc cortex NumVert, SurfArea and MeanThickness.\n",
                    ]
                    .concat(),
                );
            }
            b"crosscheck" => {
                o.check = true;
                p.put_out(b"INFO: will cross-check cortex NumVert and SurfArea with sum of all annotation structures.\n");
            }
            b"noglobal" => {
                o.global = false;
                p.put_out(b"INFO: not computing global stats\n");
            }
            b"th3" => {
                o.prisms = true;
                p.put_out(b"INFO: using TH3 volume calc\n");
            }
            b"no-th3" => {
                o.prisms = false;
                p.put_out(b"INFO: NOT using TH3 volume calc (unless you passed it a TH3 volume)\n");
            }
            _ => match lower.first() {
                Some(b't') => {
                    o.thickness = w.name();
                    p.put_err(&around("using thickness file ", &o.thickness, ".\n"));
                }
                Some(b'l') => {
                    o.label = w.name();
                    p.put_err(&around("limiting computations to label ", &o.label, ".\n"));
                }
                Some(b'm') => {
                    o.volume = w.name();
                    let before = "computing histograms on intensity values from ";
                    p.put_err(&around(before, &o.volume, "...\n"));
                }
                Some(b'h') => {
                    o.histogram = w.name();
                    let before = "writing histograms of intensity distributions to ";
                    p.put_err(&around(before, &o.histogram, "...\n"));
                }
                Some(b'v') => {
                    let [n] = w.values(p)?;
                    p.gdiag_no = atoi(n);
                }
                Some(b'a') => {
                    o.annotation = w.name();
                    let before = "computing statistics for each annotation in ";
                    p.put_err(&around(before, &o.annotation, ".\n"));
                }
                Some(b'c') => o.colours = w.name(),
                Some(b'i') => {
                    let both: [&[u8]; 2] = w.values(p)?;
                    let [low, high] = both.map(|v| atof(v) as f32);
                    o.range = Some([low, high]);
                    let one = |v: f32| text("%2.1f", v.into());
                    let t = format!(
                        "only considering thicknesses in the range [{},{}].\n",
                        one(low),
                        one(high)
                    );
                    p.put_err(t.as_bytes());
                }
                Some(b'b') => o.tabular = true,
                Some(b'f') => o.table = w.name(),
                Some(b'?' | b'u') => {
                    let t = format!(
                        "usage: {PROGRAM} [options] <subject name> <hemi> [<surface name>]\n"
                    );
                    p.put_err(t.as_bytes());
                }
                _ => {
                    p.put_err(&[b"unknown option ", &arg[..], b"\n"].concat());
                    return Err(Stop::Exit(1));
                }
            },
        }
    }
    if w.rest.len() < 2 {
        return Err(help(p));
    }
    if w.rest.len() > 3 {
        p.put_err(b"\nFlagged-options must go first in argument list.\n\n");
        return Err(help(p));
    }
    Ok((o, w.rest))
}
