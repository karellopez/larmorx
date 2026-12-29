// SPDX-License-Identifier: Apache-2.0
//! `vertexvol` (`specs/vertexvol.md`): the cortex's volume at every vertex of a hemisphere, and the area half way between its surfaces.
//!
//! Three steps, each a clean room called as a function: `mris_calc` twice for the area (`larmorx-fs-volumes`), then `mris_convert --volume`
//! (`larmorx-fs-measures`) or a product (`mris_calc` again).

use larmorx_core::defects::{FS_1976, FS_1977, FS_2464};
use larmorx_fs_core::files::Here;
use larmorx_fs_core::{Environment, Process, Stop, system};

use crate::frame::{
    as_given, idle, installed, line, plainly, programs, refuse, there, undefined, unrecognized,
    untraced, value, words,
};
use crate::shell::{Folders, date, outdated, real, whole, why};

const PROGRAM: &str = "vertexvol";
const VERSION: &str = "vertexvol 8.2.0";
const HELP: &str = include_str!("help.txt");

#[derive(Default)]
struct Options {
    subject: Option<Vec<u8>>,
    side: Option<&'static str>,
    out: Option<Vec<u8>>,
    /// The area times the thickness, not the space between the surfaces.
    product: bool,
}

fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options::default();
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        match &flag[..] {
            b"--s" => o.subject = Some(value(p, flag, &mut rest)?),
            b"--lh" => o.side = Some("lh"),
            b"--rh" => o.side = Some("rh"),
            b"--o" => o.out = Some(value(p, flag, &mut rest)?),
            b"--th3" => o.product = false,
            b"--no-th3" => o.product = true,
            // (read, and without an effect)
            b"--log" | b"--tmp" | b"--tmpdir" => {
                value(p, flag, &mut rest)?;
            }
            b"--nolog" | b"--no-log" | b"--cleanup" | b"--nocleanup" => {}
            b"--debug" => untraced(p, PROGRAM),
            _ => return Err(unrecognized(p, flag, args)),
        }
    }
    Ok(o)
}

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let args = argv.get(1..).unwrap_or_default();
    if let Some(status) = idle(p, args, HELP, VERSION) {
        return Ok(status);
    }
    installed(p, true)?;
    let o = parse(p, args)?;
    let Some(subject) = o.subject else {
        return Err(refuse(p, &[b"ERROR: must spec subject"]));
    };
    let Some(side) = o.side else {
        return Err(refuse(p, &[b"ERROR: must spec hemi"]));
    };
    let Some(subjects) = p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec) else {
        return Err(undefined(p, "SUBJECTS_DIR"));
    };
    let folder = [&subjects[..], b"/", &subject].concat();
    if !there(&folder) {
        return Err(refuse(p, &[b"ERROR: cannot find ", &subject]));
    }
    as_given(p, args);
    let folder = [&folder[..], b"/surf"].concat();
    let entered = Folders::new(p).enter(&folder).and_then(|_| {
        Here::at(&folder).map_err(|e| [&folder[..], b": ", why(&e).as_bytes(), b".\n"].concat())
    });
    let there = match entered {
        Ok(there) => there,
        Err(text) => {
            p.put_err(&text);
            return Err(Stop::Exit(1));
        }
    };
    let mut place = real(&folder);
    if cfg!(windows) {
        for c in place.iter_mut().filter(|c| **c == b'\\') {
            *c = b'/';
        }
    }
    line(p, &[&place]);
    let mut env = programs(p);
    if !env.is_set("FS_GII") {
        env.set(b"FS_GII", b"");
    }
    let relative = !whole(&subjects);
    let mut folder = folder;
    if p.mode().fix() {
        // (names that lead to their folders from the subject's too)
        let here = system::working_directory().unwrap_or_default();
        let from_here = |name: &[u8]| [&here[..], b"/", name].concat();
        for name in ["SUBJECTS_DIR", "FREESURFER_HOME"] {
            let given = env.non_empty(name).filter(|f| !whole(f)).map(from_here);
            if let Some(given) = given {
                env.set(name.as_bytes(), &given);
            }
        }
        if relative {
            folder = from_here(&folder);
        }
    }
    let end = env.get("FS_GII").unwrap_or_default().to_vec();
    let work = Work {
        folder,
        relative,
        end,
        side,
        subject,
        env,
    };
    there.enter(|| {
        work.half_way(p)?;
        if o.product {
            work.product(p, o.out)
        } else {
            work.between(p, o.out)
        }
    })?;
    line(p, &[b" "]);
    line(p, &[PROGRAM.as_bytes(), b"Done"]);
    Ok(0)
}

/// The script's work in the subject's `surf` folder, where FreeSurfer's has gone.
struct Work {
    /// That folder, as the subjects' folder gives it, and whether that one was given from the folder the script starts in.
    folder: Vec<u8>,
    relative: bool,
    /// What the names of a surface's values end with (`FS_GII`).
    end: Vec<u8>,
    side: &'static str,
    subject: Vec<u8>,
    env: Environment,
}

impl Work {
    fn own(&self, name: &str) -> Vec<u8> {
        [self.side.as_bytes(), b".", name.as_bytes(), &self.end].concat()
    }

    /// The area half way, where it is not there or older than one of those it is made from.
    fn half_way(&self, p: &mut Process) -> Result<(), Stop> {
        let [middle, white, pial] = ["area.mid", "area", "area.pial"].map(|n| self.own(n));
        if !outdated(&middle, &[white.clone(), pial.clone()]) {
            return Ok(());
        }
        self.calculated(p, &middle, [&white, b"add", &pial])?;
        self.calculated(p, &middle, [&middle, b"div", b"2"])
    }

    /// The area times the thickness.
    fn product(&self, p: &mut Process, out: Option<Vec<u8>>) -> Result<(), Stop> {
        let out = match out {
            Some(name) => [&name[..], &self.end].concat(),
            // (its own name has the ending already)
            None => {
                let name = self.own("volume");
                let twice = [&name[..], &self.end].concat();
                if twice == name {
                    name
                } else {
                    let reproduce = p.mode().reproduce();
                    let made = if reproduce { twice } else { name };
                    p.note(
                        &FS_1977,
                        format!("the file {}", String::from_utf8_lossy(&made)),
                    );
                    made
                }
            }
        };
        let [middle, thickness] = ["area.mid", "thickness"].map(|n| self.own(n));
        self.calculated(p, &out, [&middle, b"mul", &thickness])
    }

    /// `mris_calc -o <out> <a> <operation> <b>`.
    fn calculated(&self, p: &mut Process, out: &[u8], of: [&[u8]; 3]) -> Result<(), Stop> {
        let argv: [&[u8]; 6] = [b"mris_calc", b"-o", out, of[0], of[1], of[2]];
        self.step(p, &argv.map(<[u8]>::to_vec))
    }

    /// The space between the two surfaces, where it is not there or older than one of those it is made from.
    fn between(&self, p: &mut Process, out: Option<Vec<u8>>) -> Result<(), Stop> {
        let out = out.unwrap_or_else(|| self.own("volume"));
        let side = self.side;
        let sources = [
            format!("{side}.white"),
            format!("{side}.pial"),
            format!("../label/{side}.cortex.label"),
        ];
        if !outdated(&out, &sources.map(String::into_bytes)) {
            return Ok(());
        }
        let reproduce = p.mode().reproduce();
        if self.relative {
            let told = [
                "the subjects' folder from the folder the script starts in",
                "the subjects' folder from the subject's surf folder",
            ];
            p.note(&FS_1976, told[usize::from(reproduce)]);
        }
        if whole(&out) {
            let told = ["the name as it is", "the name inside the surf folder"];
            p.note(&FS_2464, told[usize::from(reproduce)]);
        }
        let mut argv = words(&["mris_convert", "--volume"]);
        argv.extend([self.subject.clone(), side.as_bytes().to_vec()]);
        argv.push(if whole(&out) && !reproduce {
            out
        } else {
            [&self.folder[..], b"/", &out].concat()
        });
        self.step(p, &argv)
    }

    /// A step: its command line, then the program. One that fails ends the script.
    fn step(&self, p: &mut Process, argv: &[Vec<u8>]) -> Result<(), Stop> {
        let command: Vec<&[u8]> = argv.iter().map(Vec::as_slice).collect();
        line(p, &command);
        if plainly(p, argv, &self.env)? == 0 {
            return Ok(());
        }
        let now = p.now();
        let now = date(p, now);
        line(p, &[&now]);
        line(p, &[b"ERROR:", PROGRAM.as_bytes()]);
        line(p, &command);
        Err(Stop::Exit(1))
    }
}
