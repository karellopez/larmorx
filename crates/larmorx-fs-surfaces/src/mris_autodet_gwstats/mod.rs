// SPDX-License-Identifier: Apache-2.0
//! `mris_autodet_gwstats` (`specs/mris_autodet_gwstats.md`): the intensities between which the white and the pial surface are looked for,
//! from an image, its white matter and the surfaces that begin the placement. [`detect`] makes them; `mris_place_surface` asks for them
//! too when it is given no file of them.

use larmorx_core::defects::{FS_1601, FS_1602, FS_1603};
use larmorx_fs_core::clib::atof;
use larmorx_fs_core::cmdargs::is_single_dash;
use larmorx_fs_core::files::{last_separator, path_of};
use larmorx_fs_core::romp::{MAX_THREADS, thread_count};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::{Surface, read};

pub(crate) mod detect;

use detect::{Given, Sides};

const PROGRAM: &str = "mris_autodet_gwstats";
const HELP: &[u8] = include_bytes!("help.txt");
/// How long a folder's or a file's name may be for FreeSurfer, bytes.
const ROOM: usize = 2000;
/// The exit status of a program that a check of its own stopped.
const ABORTED: i32 = 134;

#[derive(Default)]
struct Options {
    out: Option<Vec<u8>>,
    image: Option<Vec<u8>>,
    white_matter: Option<Vec<u8>>,
    /// One surface, or a left and a right one.
    one: Option<Vec<u8>>,
    left: Option<Vec<u8>>,
    right: Option<Vec<u8>>,
    subject: Option<Vec<u8>>,
    given: Given,
    threads: Option<i32>,
    check_only: bool,
}

const ANY_CASE: &[&str] = &[
    "--help",
    "--version",
    "--debug",
    "--checkopts",
    "--nocheckopts",
    "--threads",
    "--nthreads",
];

fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options::default();
    let mut rest = args;
    let mut told = false;
    while let Some((arg, after)) = rest.split_first() {
        if told {
            p.put_out(&[format!("{} ", rest.len()).as_bytes(), arg, b"\n"].concat());
        }
        rest = after;
        let mut name = String::from_utf8_lossy(arg).into_owned();
        let lower = name.to_ascii_lowercase();
        if ANY_CASE.contains(&lower.as_str()) {
            name = lower;
        }
        let mut several = |p: &mut Process, n: usize| {
            if rest.len() < n {
                let many = if n == 1 { "" } else { "s" };
                let need = format!(" flag needs {n} argument{many}\n");
                p.put_err(&[b"ERROR: ", &arg[..], need.as_bytes()].concat());
                return Err(Stop::Exit(255));
            }
            let (values, more) = rest.split_at(n);
            rest = more;
            Ok(values)
        };
        let mut one = |p: &mut Process| several(p, 1).map(|v| v[0].clone());
        let limit = match name.as_str() {
            "--min_border_white" | "-wlo" => Some(&mut o.given.min_border_white),
            "--max_border_white" => Some(&mut o.given.max_border_white),
            "--min_gray_at_white_border" => Some(&mut o.given.min_gray_at_white_border),
            "--max_gray" | "-ghi" => Some(&mut o.given.max_gray),
            "--max_gray_at_csf_border" => Some(&mut o.given.max_gray_at_csf_border),
            "--min_gray_at_csf_border" => Some(&mut o.given.min_gray_at_csf_border),
            "--max_csf" => Some(&mut o.given.max_csf),
            _ => None,
        };
        if let Some(limit) = limit {
            *limit = Some(atof(&one(p)?) as f32);
            continue;
        }
        match name.as_str() {
            "--help" => {
                p.put_out(HELP);
                p.put_out(b"\n\n");
                return Err(Stop::Exit(1));
            }
            "--version" => {
                p.put_out(format!("{}\n", larmorx_fs_core::version::VERSION).as_bytes());
                return Err(Stop::Exit(1));
            }
            "--debug" => told = true,
            "--checkopts" => o.check_only = true,
            "--nocheckopts" => o.check_only = false,
            "--threads" | "--nthreads" => {
                let v = one(p)?;
                o.threads = larmorx_core::cscan::sscanf_i32(&v)
                    .or(o.threads)
                    .or(Some(1));
            }
            "--o" => o.out = Some(one(p)?),
            "--i" => o.image = Some(one(p)?),
            "--wm" => o.white_matter = Some(one(p)?),
            "--surf" => o.one = Some(one(p)?),
            "--surfs" => {
                let v = several(p, 2)?;
                (o.left, o.right) = (Some(v[0].clone()), Some(v[1].clone()));
            }
            "--lh-surf" => o.left = Some(one(p)?),
            "--rh-surf" => o.right = Some(one(p)?),
            "--s" => o.subject = Some(one(p)?),
            "--sd" => {
                let v = one(p)?;
                p.put_out(&[b"using ", &v[..], b" as SUBJECTS_DIR...\n"].concat());
                p.env.set(b"SUBJECTS_DIR", &v);
            }
            _ => {
                p.put_err(&[b"ERROR: Option ", &arg[..], b" unknown\n"].concat());
                if is_single_dash(arg) {
                    p.put_err(&[b"       Did you really mean -", &arg[..], b" ?\n"].concat());
                }
                return Err(Stop::Exit(255));
            }
        }
    }
    Ok(o)
}

/// The end of a call that lacks something.
fn refuse(p: &mut Process, what: &str) -> Stop {
    p.put_out(format!("ERROR: {what}\n").as_bytes());
    Stop::Exit(1)
}

/// The files of the subject that were not named.
fn of_subject(p: &mut Process, o: &mut Options) -> Result<(), Stop> {
    let Some(subject) = &o.subject else {
        return Ok(());
    };
    let folder = p.env.get("SUBJECTS_DIR").unwrap_or(b"(null)").to_vec();
    for (to, name) in [
        (&mut o.image, "mri/brain.finalsurfs.mgz"),
        (&mut o.white_matter, "mri/wm.mgz"),
        (&mut o.left, "surf/lh.orig"),
        (&mut o.right, "surf/rh.orig"),
    ] {
        if to.is_some() {
            continue;
        }
        let path = [&folder[..], b"/", subject, b"/", name.as_bytes()].concat();
        if path.len() >= ROOM {
            if p.mode().reproduce() {
                p.note(&FS_1602, "FreeSurfer's abort");
                p.put_err(b"*** buffer overflow detected ***: terminated\n");
                return Err(Stop::Exit(ABORTED));
            }
            p.note(&FS_1602, "the whole name taken");
        }
        *to = Some(path);
    }
    Ok(())
}

/// The hemisphere a surface's name says: 1 left, 2 right, -1 neither.
fn side_of(name: &[u8]) -> i32 {
    // (behind the system's own separator, as every name)
    let base = &name[last_separator(name).map_or(0, |i| i + 1)..];
    match base.get(..2) {
        Some(b"lh") => 1,
        Some(b"rh") => 2,
        _ => -1,
    }
}

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, left) = p.handle_version_option(argv, PROGRAM.as_bytes());
    if versions > 0 && left.len() == 1 {
        return Ok(0);
    }
    if left.len() <= 1 {
        p.put_out(HELP);
        return Ok(1);
    }
    p.diag_init();
    // (the program shows its library's lines whatever the environment says: observed)
    p.gdiag |= larmorx_fs_core::mri::geom::DIAG_SHOW;
    let mut o = parse(p, &left[1..])?;
    let Some(out) = o.out.clone() else {
        return Err(refuse(p, "no output set"));
    };
    of_subject(p, &mut o)?;
    let Some(image) = &o.image else {
        return Err(refuse(p, "no input volume set"));
    };
    let Some(white_matter) = &o.white_matter else {
        return Err(refuse(p, "no wm volume set"));
    };
    match (&o.one, &o.left, &o.right) {
        (None, None, None) => return Err(refuse(p, "no surface set")),
        (Some(_), Some(_), _) => return Err(refuse(p, "cannot spec lhsurf and insurf")),
        (Some(_), None, Some(_)) => return Err(refuse(p, "cannot spec rhsurf and insurf")),
        _ => {}
    }
    if o.check_only {
        return Ok(0);
    }
    let threads = o.threads.map_or_else(
        || thread_count(p.env.get("OMP_NUM_THREADS")),
        |n| (n.max(1) as usize).min(MAX_THREADS),
    );
    header(p, &left);
    let say = |p: &mut Process, what: &str, name: &[u8]| {
        p.put_out(&[what.as_bytes(), name, b"\n"].concat());
    };
    say(p, "Reading in intensity volume ", image);
    let mut t1 = crate::volumes::read_whole(p, image)?.ok_or(Stop::Exit(1))?;
    say(p, "Reading in wm volume ", white_matter);
    let mut wm = crate::volumes::read_whole(p, white_matter)?.ok_or(Stop::Exit(1))?;
    let surface = |p: &mut Process, name: &Option<Vec<u8>>, what: &str| {
        let Some(name) = name else {
            return Ok(None);
        };
        say(p, &format!("Reading in {what} "), name);
        let s: Option<Surface> = read::mris_read(p, name, true)?;
        s.map(Some).ok_or(Stop::Exit(1))
    };
    let left_one = surface(p, &o.left, "lhsurf")?;
    let right_one = surface(p, &o.right, "rhsurf")?;
    let one = surface(p, &o.one, "surf")?;
    let sides = match &one {
        Some(s) => Sides::One(s, o.one.as_ref().map_or(-1, |n| side_of(n))),
        None => Sides::Two {
            left: left_one.as_ref(),
            right: right_one.as_ref(),
        },
    };
    let stats = detect::detect(p, &mut t1, &mut wm, &sides, &o.given, threads)?;
    let written = std::fs::write(path_of(&out), stats.written());
    let mut status = 0;
    if let Err(why) = written {
        if p.mode().reproduce() {
            p.note(&FS_1603, "status 0");
        } else {
            p.note(&FS_1603, "status 1");
            let why = larmorx_fs_core::clib::strerror(why.raw_os_error().unwrap_or(2));
            p.put_err(
                &[
                    b"ERROR: could not open ",
                    &out[..],
                    b" for writing: ",
                    why.as_bytes(),
                    b"\n",
                ]
                .concat(),
            );
            status = 1;
        }
    }
    let peak = p.vm_peak();
    p.put_out(
        format!("#VMPC# mris_autodet_gwstats VmPeak  {peak}\nmris_autodet_gwstats done\n")
            .as_bytes(),
    );
    Ok(status)
}

/// The lines before the work: the version, the folder, the call.
fn header(p: &mut Process, argv: &[Vec<u8>]) {
    let folder = std::env::current_dir().unwrap_or_default();
    let mut folder = folder.display().to_string();
    if folder.len() >= ROOM {
        let how = if p.mode().reproduce() {
            folder.clear();
            "nothing"
        } else {
            "the whole name"
        };
        p.note(&FS_1601, how);
    }
    let subjects = p.env.get("SUBJECTS_DIR").unwrap_or(b"(null)").to_vec();
    let version = larmorx_fs_core::version::VERSION;
    p.put_out(format!("{version}\n\ncd {folder}\nsetenv SUBJECTS_DIR ").as_bytes());
    p.put_out(&subjects);
    p.put_out(b"\n");
    for a in argv {
        p.put_out(&[&a[..], b" "].concat());
    }
    p.put_out(b"\n\n");
    p.flush();
}
