// SPDX-License-Identifier: Apache-2.0
//! The command line and the lines about its parameters (`specs/mris_fix_topology.md` §1).

use larmorx_core::defects::FS_1525;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::clib::{atof, atoi, strtol};
use larmorx_fs_core::{Process, Stop};

use super::HELP;

/// A number as C prints it.
pub(crate) fn text(form: &str, v: f64) -> String {
    String::from_utf8_lossy(&sprintf_f64(form.as_bytes(), v)).into_owned()
}

/// How a defect's triangles are looked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Search {
    Greedy,
    Random,
    Genetic,
}

/// What the options ask for.
#[derive(Clone, Debug)]
pub(crate) struct Options {
    pub sphere: Vec<u8>,
    pub inflated: Vec<u8>,
    pub original: Vec<u8>,
    pub out: Vec<u8>,
    pub defect: Vec<u8>,
    pub brain: Vec<u8>,
    pub wm: Vec<u8>,
    pub folder: Vec<u8>,
    pub subjects: Option<Vec<u8>>,
    pub suffix: Vec<u8>,
    pub mgz: bool,
    pub threads: Option<i32>,
    pub seed: Option<i64>,
    /// Rounds of smoothing on the sphere (`-sphere_smooth`) and of the soap bubble at the end (`-s`).
    pub sphere_smooth: i32,
    pub smooth_after: i32,
    pub search: Search,
    /// The weights of the intensities, the normals' dots, the curvatures and the volume.
    pub weights: [f64; 4],
    pub resolution: i32,
    /// Patches a generation, generations without a change, generations at most (-1: no limit).
    pub patches: i32,
    pub unchanged: i32,
    pub generations: i32,
    pub keep: bool,
    pub eliminate: bool,
    pub variable: bool,
    pub select: bool,
    pub edge_table: bool,
    pub smooth: i32,
    pub fit: bool,
    pub verbose: i32,
    pub uncross: bool,
    pub only: i32,
    pub write_inflated: bool,
    pub divide: bool,
    /// The folder a defect's files go to, and which defect's (below 0: every one's).
    pub save: Option<(Vec<u8>, i32)>,
    /// The first option given that this program does not do yet.
    pub missing: Option<String>,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            sphere: b"qsphere.nofix".to_vec(),
            inflated: b"inflated.nofix".to_vec(),
            original: b"orig.nofix".to_vec(),
            out: b"orig".to_vec(),
            defect: b"defect".to_vec(),
            brain: b"brain".to_vec(),
            wm: b"wm".to_vec(),
            folder: b"surf".to_vec(),
            subjects: None,
            suffix: Vec::new(),
            mgz: true,
            threads: None,
            seed: None,
            sphere_smooth: 5,
            smooth_after: 5,
            search: Search::Greedy,
            weights: [1.0; 4],
            resolution: -1,
            patches: 10,
            unchanged: 10,
            generations: -1,
            keep: false,
            eliminate: false,
            variable: false,
            select: false,
            edge_table: false,
            smooth: 0,
            fit: false,
            verbose: 1,
            uncross: true,
            only: -1,
            write_inflated: false,
            divide: true,
            save: None,
            missing: None,
        }
    }
}

/// The help and the end.
pub(super) fn help(p: &mut Process) -> Stop {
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

    /// FS-1525: an option without its value.
    fn refuse(&self, p: &mut Process) -> Stop {
        p.note(
            &FS_1525,
            "an option without its value: an error and status 1",
        );
        p.put_err(
            &[
                b"mris_fix_topology: option ",
                self.option,
                b" needs a value\n",
            ]
            .concat(),
        );
        Stop::Exit(1)
    }

    fn name(&mut self, p: &mut Process) -> Result<Vec<u8>, Stop> {
        if let Some(v) = self.next() {
            return Ok(v.to_vec());
        }
        if p.mode().reproduce() {
            p.note(&FS_1525, "a missing name used as (null)");
            return Ok(b"(null)".to_vec());
        }
        Err(self.refuse(p))
    }

    fn number(&mut self, p: &mut Process) -> Result<&'a [u8], Stop> {
        if let Some(v) = self.next() {
            return Ok(v);
        }
        if p.mode().reproduce() {
            p.note(&FS_1525, "a missing number: FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        Err(self.refuse(p))
    }

    fn int(&mut self, p: &mut Process) -> Result<i32, Stop> {
        Ok(atoi(self.number(p)?))
    }

    fn float(&mut self, p: &mut Process) -> Result<f64, Stop> {
        Ok(atof(self.number(p)?))
    }
}

/// The options and the names after them.
#[allow(clippy::too_many_lines)]
pub(crate) fn parse<'a>(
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
        let lower = String::from_utf8_lossy(&name.to_ascii_lowercase()).into_owned();
        // what it says: on standard error, or on standard output
        let mut said: Vec<u8> = Vec::new();
        let mut printed: Vec<u8> = Vec::new();
        let quoted =
            |a: &str, n: &[u8], b: &str| [a.as_bytes(), b"'", n, b"'", b.as_bytes()].concat();
        let missing = |o: &mut Options| {
            let what = String::from_utf8_lossy(arg).into_owned();
            o.missing.get_or_insert(what);
        };
        match lower.as_str() {
            "-help" | "-usage" => return Err(help(p)),
            "-version" | "version" => {
                p.put_err(&[&Process::version_line(super::PROGRAM.as_bytes())[..], b"\n"].concat());
                return Err(Stop::Exit(1));
            }
            "name" | "sphere" => {
                o.sphere = w.name(p)?;
                said = quoted("reading spherical homeomorphism from ", &o.sphere, "");
            }
            "inflated" => {
                o.inflated = w.name(p)?;
                said = quoted("reading inflated coordinates from ", &o.inflated, "");
            }
            "wm" => {
                o.wm = w.name(p)?;
                said = quoted("reading wm segmentation from ", &o.wm, "");
            }
            "orig" => {
                o.original = w.name(p)?;
                said = quoted("reading original coordinates from ", &o.original, "");
            }
            "defect" => {
                o.defect = w.name(p)?;
                printed = quoted("defect basename set to ", &o.defect, "");
            }
            "out" => {
                o.out = w.name(p)?;
                printed = quoted("writing corrected surface to ", &o.out, "");
            }
            "brain" => {
                o.brain = w.name(p)?;
                said = quoted("using ", &o.brain, " as brain volume");
            }
            "surf" => {
                o.folder = w.name(p)?;
                said = quoted("using ", &o.folder, " instead of surf subdirectory");
            }
            "verbose" | "verbose_low" | "warnings" | "errors" => {
                let (n, t) = match lower.as_str() {
                    "verbose" => (1, "verbose mode on (default mode)"),
                    "verbose_low" => (2, "verbose mode on (default+low mode)"),
                    "warnings" => (3, "verbose mode on (medium mode): printing warnings"),
                    _ => (
                        4,
                        "verbose mode on (high mode): exiting when warnings appear",
                    ),
                };
                o.verbose = n;
                said = t.into();
                if n > 2 {
                    missing(&mut o);
                }
            }
            "sphere_smooth" => {
                o.sphere_smooth = w.int(p)?;
                let n = o.sphere_smooth;
                said = format!("smoothing spherical representation for {n} iterations").into();
            }
            "rusage" => {
                w.next();
            }
            "int" => o.uncross = false,
            "movie" => {
                missing(&mut o);
                said = b"movie mode on".to_vec();
            }
            "intersect" => {
                if w.int(p)? != 0 {
                    missing(&mut o);
                    said = b"check if the final surface self-intersects".to_vec();
                }
            }
            "mappings" => {
                if w.int(p)? != 0 {
                    missing(&mut o);
                    said = b"generate several different mappings".to_vec();
                }
            }
            "correct_defect" => {
                o.only = w.int(p)?;
                said = format!("correct defect {} only", o.only).into();
            }
            "mri" | "curv" | "qcurv" | "unmri" => {
                let v = w.float(p)?;
                let k = match lower.as_str() {
                    "mri" => 0,
                    "curv" => 1,
                    "qcurv" => 2,
                    _ => 3,
                };
                o.weights[k] = v;
                if k == 3 && o.resolution < 1 {
                    o.resolution = 2;
                }
                said = format!("setting l_{lower} = {}", text("%2.2f", v)).into();
            }
            "vol" => {
                let n = w.int(p)?;
                o.resolution = if n < 1 { 2 } else { n };
                said = format!("setting the volume resolution to {}", o.resolution).into();
            }
            "patches" => {
                o.patches = w.int(p)?;
                said = format!("using {} defect patches/generation...", o.patches).into();
            }
            "generations" => {
                o.unchanged = w.int(p)?;
                let n = o.unchanged;
                said =
                    format!("terminating evolution after {n} generations without change...").into();
            }
            "niters" => {
                o.generations = w.int(p)?;
                let n = o.generations;
                said = format!("stopping genetic algorithm after {n} iterations").into();
            }
            "ga" | "optimize" => {
                o.search = Search::Genetic;
                (o.keep, o.eliminate, o.variable, o.select) = (false, true, false, true);
                (o.smooth, o.fit, o.resolution) = (2, true, 2);
                o.weights = [1.0, 1.0, 1.0, 10.0];
                (o.smooth_after, o.divide) = (0, false);
                said = if lower == "ga" {
                    b"using genetic algorithm with optimized parameters".to_vec()
                } else {
                    b"using optimized parameters".to_vec()
                };
            }
            "match" => {
                o.fit = w.int(p)? != 0;
                let not = if o.fit { "" } else { "do not " };
                said = format!("{not}match patch onto surface using local intensities").into();
            }
            "smooth" => {
                o.smooth = w.int(p)?;
                said = if o.smooth == 0 {
                    b"do not smooth patch".to_vec()
                } else {
                    format!("smooth patch with mode {}", o.smooth).into()
                };
            }
            "select" => {
                o.select = w.int(p)? != 0;
                said = if o.select {
                    b"using qsphere to infer potential solutions".to_vec()
                } else {
                    b"random initial selection".to_vec()
                };
            }
            "save" => {
                let folder = w.name(p)?;
                let n = w.int(p)?;
                said = [b"save results in folder ", &folder[..], b" for "].concat();
                said.extend(if n >= 0 {
                    format!("the patch {n}").into_bytes()
                } else {
                    b"all patches".to_vec()
                });
                o.save = Some((folder, n));
            }
            "genetic" => {
                o.search = Search::Genetic;
                if o.resolution <= 0 {
                    o.resolution = 2;
                }
                said = b"using genetic algorithm".to_vec();
            }
            "random" => {
                let n = w.int(p)?;
                o.search = Search::Random;
                said = format!("using random search with {n} iterations to retessellate").into();
            }
            "variable" => {
                o.variable = w.int(p)? != 0;
                said = if o.variable {
                    b"ordering dependant final number of vertices".to_vec()
                } else {
                    b"keeping all vertices in ordered retessellation".to_vec()
                };
            }
            "eliminate" => {
                o.eliminate = w.int(p)? != 0;
                said = if o.eliminate {
                    b"eliminate the less used vertices during search".to_vec()
                } else {
                    b"keep all vertices during search".to_vec()
                };
            }
            "keep" => {
                o.keep = w.int(p)? != 0;
                said = if o.keep {
                    b"keep every vertex in the defect before search".to_vec()
                } else {
                    b"select defective vertices in each defect before search".to_vec()
                };
            }
            "edge_table" => {
                o.edge_table = w.int(p)? != 0;
                said = if o.edge_table {
                    b"use precomputed edge table".to_vec()
                } else {
                    b"do not use precomputed edge table".to_vec()
                };
            }
            "diag" => {
                missing(&mut o);
                printed = b"saving diagnostic information....".to_vec();
            }
            "diagonly" => {
                missing(&mut o);
                printed = b"saving diagnostic information and exiting....".to_vec();
            }
            "sdir" => {
                let v = w.name(p)?;
                said = [b"using ", &v[..], b" as subjects_dir"].concat();
                o.subjects = Some(v);
            }
            "wi" => {
                o.write_inflated = true;
                said = [b"writing fixed inflated coordinates to ", &o.inflated[..]].concat();
            }
            "suffix" => {
                o.suffix = w.name(p)?;
                said = quoted("adding suffix ", &o.suffix, " to output names");
            }
            "add" => {
                o.divide = true;
                said = b"adding vertices after retessellation".to_vec();
            }
            "noadd" => {
                o.divide = false;
                said = b"not adding vertices after retessellation".to_vec();
            }
            "openmp" | "threads" => {
                let n = w.int(p)?;
                o.threads = Some(n);
                said = format!("Setting OMP_NUM_THREADS={n}").into();
            }
            "seed" => {
                let v = strtol(w.number(p)?);
                o.seed = Some(v);
                p.set_random_seed(v);
                said = format!("setting seed for random number genererator to {v}").into();
            }
            "mgz" => {
                o.mgz = true;
                printed = b"INFO: assuming .mgz format".to_vec();
            }
            "nomgz" => {
                o.mgz = false;
                printed = b"INFO: assuming no .mgz format".to_vec();
            }
            _ => match lower.bytes().next() {
                Some(b's') => {
                    o.smooth_after = w.int(p)?;
                    let n = o.smooth_after;
                    printed = format!("smoothing corrected surface for {n} iterations").into();
                }
                Some(b'?' | b'h' | b'u') => return Err(help(p)),
                Some(b'v') => {
                    w.int(p)?;
                    missing(&mut o);
                }
                _ => {
                    p.put_err(&[b"unknown option ", &arg[..], b"\n"].concat());
                    return Err(help(p));
                }
            },
        }
        if !said.is_empty() {
            said.push(b'\n');
            p.put_err(&said);
        }
        if !printed.is_empty() {
            printed.push(b'\n');
            p.put_out(&printed);
        }
    }
    let rest = w.rest;
    // (what is not there yet, whatever the order of the options)
    let not_yet = [
        (
            o.search != Search::Genetic,
            "a search other than the genetic one (-ga)",
        ),
        (o.variable, "-variable"),
        (o.edge_table, "-edge_table"),
        (!matches!(o.smooth, 0..=2), "this form of -smooth"),
        (o.divide, "the division of long edges (-add)"),
        (o.smooth_after > 0, "the soap bubble (-s)"),
    ];
    for (is, what) in not_yet {
        if is && o.missing.is_none() {
            o.missing = Some(what.into());
        }
    }
    Ok((o, rest))
}

/// The parameters as the program reports them (§1.1).
pub(crate) fn tell(p: &mut Process, o: &Options) {
    let stars = "*".repeat(61);
    let mut t = format!("\n{stars}\nTopology Correction Parameters\n");
    let one = |v: f64| text("%1.1f", f64::from(v as f32));
    match o.search {
        Search::Greedy => t += "retessellation mode :          greedy search\n",
        Search::Random => t += "retessellation mode :          random search\n",
        Search::Genetic => {
            t += "retessellation mode:           genetic search\n";
            t += &format!("number of patches/generation : {}\n", o.patches);
            t += &format!("number of generations :        {}\n", o.unchanged);
            if o.generations > 0 {
                t += &format!("stopping after {} iterations\n", o.generations);
            }
            let [mri, curv, qcurv, unmri] = o.weights.map(one);
            t += &format!("surface mri loglikelihood coefficient :         {mri}\n");
            t += &format!("volume mri loglikelihood coefficient :          {unmri}\n");
            t += &format!("normal dot loglikelihood coefficient :          {curv}\n");
            t += &format!("quadratic curvature loglikelihood coefficient : {qcurv}\n");
            t += &format!(
                "volume resolution :                             {}\n",
                o.resolution
            );
            t += &format!(
                "eliminate vertices during search :              {}\n",
                i32::from(o.eliminate)
            );
            t += &format!(
                "initial patch selection :                       {}\n",
                i32::from(o.select)
            );
        }
    }
    for (name, v) in [
        (
            "select all defect vertices :                    ",
            i32::from(o.keep),
        ),
        (
            "ordering dependant retessellation:              ",
            i32::from(o.variable),
        ),
        (
            "use precomputed edge table :                    ",
            i32::from(o.edge_table),
        ),
        ("smooth retessellated patch :                    ", o.smooth),
        (
            "match retessellated patch :                     ",
            i32::from(o.fit),
        ),
        (
            "verbose mode :                                  ",
            o.verbose,
        ),
    ] {
        t += &format!("{name}{v}\n");
    }
    t += &format!("\n{stars}\n");
    p.put_err(t.as_bytes());
}
