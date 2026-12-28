// SPDX-License-Identifier: Apache-2.0
//! `vertexvol` (`specs/vertexvol.md`): the cortex's volume at every vertex of a hemisphere, and the area half way between its surfaces.
//!
//! Three steps, each a clean room called as a function: `mris_calc` twice for the area (`larmorx-fs-volumes`), then `mris_convert --volume`
//! (`larmorx-fs-measures`) or a product (`mris_calc` again).

use larmorx_core::defects::{FS_1976, FS_1977};
use larmorx_fs_core::{Environment, Process, Stop};

use crate::frame::{
    as_given, idle, installed, line, plainly, programs, refuse, there, undefined, unrecognized,
    untraced, value, words,
};
use crate::shell::{Folders, date, outdated, real, whole};
use crate::steps::called;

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
    if let Err(text) = Folders::new(p).enter(&folder) {
        p.put_err(&text);
        return Err(Stop::Exit(1));
    }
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
    let end = env.get("FS_GII").unwrap_or_default().to_vec();
    let mut work = Work {
        given: [&folder[..], b"/"].concat(),
        inside: [&place[..], b"/./"].concat(),
        place,
        end,
        side,
        subject,
        env,
    };
    work.half_way(p)?;
    if o.product {
        work.product(p, o.out)?;
    } else {
        work.between(p, o.out, &subjects)?;
    }
    line(p, &[b" "]);
    line(p, &[PROGRAM.as_bytes(), b"Done"]);
    Ok(0)
}

struct Work {
    /// The subject's `surf` folder, a separator after it: as it was given, as the steps' names begin that the script gives without a folder
    /// (it has gone there, larmorx stays), and its real name.
    given: Vec<u8>,
    inside: Vec<u8>,
    place: Vec<u8>,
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

    /// A name as it is found from the `surf` folder.
    fn at(&self, name: &[u8]) -> Vec<u8> {
        if whole(name) {
            name.to_vec()
        } else {
            [&self.inside[..], name].concat()
        }
    }

    /// The area half way, where it is not there or older than one of those it is made from.
    fn half_way(&self, p: &mut Process) -> Result<(), Stop> {
        let [middle, white, pial] = ["area.mid", "area", "area.pial"].map(|n| self.own(n));
        if !outdated(&self.at(&middle), &[self.at(&white), self.at(&pial)]) {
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

    /// `mris_calc -o <out> <a> <operation> <b>`: each is a file's name but the operation and a number.
    fn calculated(&self, p: &mut Process, out: &[u8], of: [&[u8]; 3]) -> Result<(), Stop> {
        let shown: [&[u8]; 6] = [b"mris_calc", b"-o", out, of[0], of[1], of[2]];
        let shown = shown.map(<[u8]>::to_vec);
        let mut real = shown.to_vec();
        real[2] = self.at(out);
        // (a name without a dot gets an ending, and the folder's name may have one)
        if !out.contains(&b'.') {
            real[2].extend_from_slice(b".crv");
        }
        real[3] = self.at(of[0]);
        if of[1] != b"div" {
            real[5] = self.at(of[2]);
        }
        self.step(p, &shown, &real, &self.env, |text| self.said(text))
    }

    /// The space between the two surfaces, where it is not there or older than one of those it is made from.
    fn between(
        &mut self,
        p: &mut Process,
        out: Option<Vec<u8>>,
        subjects: &[u8],
    ) -> Result<(), Stop> {
        let out = out.unwrap_or_else(|| self.own("volume"));
        let side = self.side;
        let sources = [
            format!("{side}.white"),
            format!("{side}.pial"),
            format!("../label/{side}.cortex.label"),
        ];
        let sources = sources.map(|name| self.at(name.as_bytes()));
        if !outdated(&self.at(&out), &sources) {
            return Ok(());
        }
        let mut shown = words(&["mris_convert", "--volume"]);
        shown.extend([self.subject.clone(), side.as_bytes().to_vec()]);
        shown.push([&self.given[..], &out].concat());
        let (mut real, mut env) = (shown.clone(), self.env.clone());
        let reproduce = p.mode().reproduce();
        if !whole(subjects) {
            let told = [
                "the subjects' folder from the folder the script starts in",
                "the subjects' folder from the subject's surf folder",
            ];
            p.note(&FS_1976, told[usize::from(reproduce)]);
        }
        if reproduce {
            // (a folder's name that is not whole leads elsewhere from where the script has gone)
            for name in ["SUBJECTS_DIR", "FREESURFER_HOME"] {
                let folder = env.get(name).unwrap_or_default().to_vec();
                env.set(name.as_bytes(), &self.at(&folder));
            }
            real[4] = self.at(&shown[4]);
        }
        self.step(p, &shown, &real, &env, |text| {
            called(text, &[(self.inside.clone(), Vec::new())])
        })
    }

    /// What `mris_calc` says, with the names as the script gives them. A title stands to the right of its 50 columns; the library of GIFTI's
    /// files has whole names.
    fn said(&self, text: &[u8]) -> Vec<u8> {
        const COLUMNS: usize = 50;
        if text.starts_with(b"** failed to open GIFTI XML file '") {
            let whole = [&self.place[..], b"/"].concat();
            return called(text, &[(self.inside.clone(), whole)]);
        }
        let text = called(text, &[(self.inside.clone(), Vec::new())]);
        let title = text.trim_ascii_start();
        if !title.starts_with(b"Saving result to '") {
            return text;
        }
        let mut out = vec![b' '; COLUMNS.saturating_sub(title.len())];
        out.extend_from_slice(title);
        out
    }

    /// A step: its command line, then the program (`real`: with the names that lead to its files). One that fails ends the script.
    fn step(
        &self,
        p: &mut Process,
        shown: &[Vec<u8>],
        real: &[Vec<u8>],
        env: &Environment,
        said: impl Fn(&[u8]) -> Vec<u8>,
    ) -> Result<(), Stop> {
        let command: Vec<&[u8]> = shown.iter().map(Vec::as_slice).collect();
        line(p, &command);
        if plainly(p, real, env, said)? == 0 {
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
