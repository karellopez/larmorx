// SPDX-License-Identifier: Apache-2.0
//! `defect2seg` (`specs/defect2seg.md`): the defects of a subject's uncorrected surfaces as a segmentation, and as a set of points each.

mod options;

use larmorx_core::defects::{FS_1503, FS_1504, FS_1505, FS_1508};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::{Environment, Process, Stop};

use crate::frame::{
    Frame, Head, LogName, as_given, idle, installed, make_folder, output_folder, refuse, there,
    undefined, words,
};
use crate::shell::parts_of;
use crate::steps::{Before, together};
use crate::temporary;
use options::{Options, Side, parse};

const PROGRAM: &str = "defect2seg";
const VERSION: &str = "defect2seg 8.2.0";
const HELP: &str = include_str!("help.txt");

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let args = argv.get(1..).unwrap_or_default();
    let home = installed(p, false)?;
    if let Some(status) = idle(p, args, HELP, VERSION) {
        return Ok(status);
    }
    let mut o = parse(p, args)?;
    if let Some(subjects) = o.subjects.take() {
        p.env.set(b"SUBJECTS_DIR", &subjects);
    }
    if !p.env.is_set("FS_GII") {
        p.env.set(b"FS_GII", b"");
    }
    let cortex = whose_cortex(p, &mut o)?;
    let (out, template) = checked(p, &o, cortex.as_ref())?;
    as_given(p, args);

    let mut f = Frame::new(p, PROGRAM, "Defect2seg");
    let folder = output_folder(f.p, &out)?;
    let temporary = match &o.temporary {
        Some(name) => name.clone(),
        None => temporary::folder(f.p, &folder)?,
    };
    make_folder(f.p, &temporary);
    match &o.log {
        LogName::Own => f.log_to([&folder[..], b"/defect2seg.log"].concat())?,
        LogName::Given(name) => f.log_to(name.clone())?,
        LogName::No => {}
    }
    let subjects = f.p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec);
    if subjects.is_none() {
        let told = ["the work without it", "FreeSurfer's end"];
        let reproduce = f.p.mode().reproduce();
        f.p.note(&FS_1505, told[usize::from(reproduce)]);
        if reproduce {
            f.dated();
            return Err(undefined(f.p, "SUBJECTS_DIR"));
        }
    }
    f.begin(
        &Head {
            home: home.as_deref(),
            subjects: Some(subjects.as_deref().unwrap_or_default()),
            version: Some(VERSION.as_bytes()),
            process: true,
            jobs: &[("PBS_JOBID", "pbsjob")],
            ..Head::default()
        },
        args,
    );
    let work = Work {
        cortex: cortex.unwrap_or_else(|| Cortex {
            segmentation: None,
            labels: ["lh", "rh"]
                .map(|side| [&temporary[..], b"/", side.as_bytes(), LABEL].concat()),
        }),
        o,
        out,
        template,
    };
    let env = f.programs();
    work.go(&mut f, &env)?;
    if !work.o.kept {
        let _ = std::fs::remove_dir_all(path_of(&temporary));
    }
    work.end(&mut f);
    Ok(0)
}

/// The end of a cortex label's name.
const LABEL: &[u8] = b".nofix.cortex.label";

/// What the defects are held to with `--cortex`: the segmentation that the cortex's labels are made from, and both labels.
struct Cortex {
    segmentation: Option<Vec<u8>>,
    labels: [Vec<u8>; 2],
}

/// `--s`: the files of a subject, in place of those that were given (§2.1); what its cortex is made from.
fn whose_cortex(p: &mut Process, o: &mut Options) -> Result<Option<Cortex>, Stop> {
    let Some(subject) = &o.subject else {
        return Ok(None);
    };
    let Some(subjects) = p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec) else {
        return Err(undefined(p, "SUBJECTS_DIR"));
    };
    let folder = [&subjects[..], b"/", subject].concat();
    if !there(&folder) {
        return Err(refuse(p, &[b"ERROR: cannot find ", subject]));
    }
    let within = |name: &str| [&folder[..], b"/", name.as_bytes()].concat();
    let own = LogName::Given(within("scripts/defect2seg.log"));
    if o.log == LogName::Own {
        o.log = own;
    } else {
        let reproduce = p.mode().reproduce();
        let told = [
            "the log that was asked for",
            "the log in the subject's folder",
        ];
        p.note(&FS_1508, told[usize::from(reproduce)]);
        if reproduce {
            o.log = own;
        }
    }
    o.template = Some(within("mri/orig.mgz"));
    let first = o.only.map_or(String::new(), |side| format!("{side}."));
    o.out = Some(within(&format!("mri/{first}surface.defects.mgz")));
    let end = p.env.get("FS_GII").unwrap_or_default().to_vec();
    let files = |side: &str, offset: &str| Side {
        surface: [&within(&format!("surf/{side}.orig.nofix"))[..], &end].concat(),
        defects: [&within(&format!("surf/{side}.defect_labels"))[..], &end].concat(),
        points: within(&format!("surf/{side}.defects.pointset")),
        offset: offset.as_bytes().to_vec(),
    };
    if o.only != Some("rh") {
        o.left = Some(files("lh", "1000"));
    }
    if o.only != Some("lh") {
        o.right = Some(files("rh", "2000"));
    }
    let label = |side: &str| [&within(&format!("label/{side}"))[..], LABEL].concat();
    Ok(Some(Cortex {
        segmentation: Some(within("mri/aseg.presurf.mgz")),
        labels: [label("lh"), label("rh")],
    }))
}

/// The checks (§2.2): the output's name and the template's.
fn checked(
    p: &mut Process,
    o: &Options,
    cortex: Option<&Cortex>,
) -> Result<(Vec<u8>, Vec<u8>), Stop> {
    if o.left.is_none() && o.right.is_none() {
        return Err(refuse(p, &[b"ERROR: must spec at least one surf"]));
    }
    let Some(template) = &o.template else {
        return Err(refuse(p, &[b"ERROR: must spec template"]));
    };
    let mut needed: Vec<&Vec<u8>> = Vec::new();
    for side in [&o.left, &o.right].into_iter().flatten() {
        needed.extend([&side.surface, &side.defects]);
    }
    needed.push(template);
    if o.cortex {
        needed.extend(cortex.and_then(|c| c.segmentation.as_ref()));
    }
    if let Some(missing) = needed.into_iter().find(|name| !there(name)) {
        return Err(refuse(p, &[b"ERROR: cannot find ", missing]));
    }
    if o.cortex && cortex.is_none() {
        if p.mode().fix() {
            p.note(&FS_1503, "an error before anything is made");
            return Err(refuse(
                p,
                &[
                    b"ERROR: --cortex needs --s: no option names the segmentation the cortex label is made from",
                ],
            ));
        }
        p.note(&FS_1503, "the step without its segmentation");
    }
    let Some(out) = &o.out else {
        p.put_err(b"outputseg: Undefined variable.\nmkdir: missing operand\nTry 'mkdir --help' for more information.\npushd: No other directory.\n");
        return Err(Stop::Exit(1));
    };
    Ok((out.clone(), template.clone()))
}

struct Work {
    o: Options,
    out: Vec<u8>,
    template: Vec<u8>,
    cortex: Cortex,
}

impl Work {
    /// The commands (§3, step 4): three a hemisphere, the left one first.
    fn steps(&self) -> Vec<Vec<Vec<u8>>> {
        let mut steps = Vec::new();
        for (side, label) in [&self.o.left, &self.o.right]
            .into_iter()
            .zip(&self.cortex.labels)
        {
            let Some(s) = side else { continue };
            // (the second hemisphere is put into the first one's volume)
            let second = std::ptr::eq(label, &self.cortex.labels[1]) && self.o.left.is_some();
            if self.o.cortex {
                let mut argv = words(&["mri_label2label", "--label-cortex"]);
                argv.push(s.surface.clone());
                argv.extend(self.cortex.segmentation.clone());
                argv.extend([b"0".to_vec(), label.clone()]);
                steps.push(argv);
            }
            let mut argv = words(&["mri_label2vol", "--defects"]);
            argv.extend([s.surface.clone(), s.defects.clone()]);
            argv.push(if second { &self.out } else { &self.template }.clone());
            argv.push(s.offset.clone());
            argv.push(if second { b"1" } else { b"0" }.to_vec());
            argv.push(self.out.clone());
            argv.extend(self.o.cortex.then(|| label.clone()));
            steps.push(argv);
            let mut argv = words(&["mris_defects_pointset", "-s"]);
            argv.extend([s.surface.clone(), b"-d".to_vec(), s.defects.clone()]);
            argv.extend([b"-o".to_vec(), s.points.clone()]);
            if self.o.cortex {
                argv.extend([b"--label".to_vec(), label.clone()]);
            }
            steps.push(argv);
        }
        steps
    }

    /// The steps, one after the other; the two labels, most of the work, at once where the threads allow it.
    fn go(&self, f: &mut Frame, env: &Environment) -> Result<(), Stop> {
        let steps = self.steps();
        let labels: Vec<usize> = (0..steps.len())
            .filter(|&k| steps[k][0] == b"mri_label2label")
            .collect();
        let argvs: Vec<&[Vec<u8>]> = labels.iter().map(|&k| &steps[k][..]).collect();
        let mut before = Some(Before::of(&self.cortex.labels[1]));
        let kept = together(&argvs, env, f.p.mode());
        let early = kept.is_some();
        let mut kept = kept.unwrap_or_default().into_iter();
        for (k, argv) in steps.iter().enumerate() {
            f.tell_words(&argv.iter().map(Vec::as_slice).collect::<Vec<_>>());
            let turn = if labels.contains(&k) {
                kept.next()
            } else {
                None
            };
            let done = f.run_or(turn, argv, env);
            if done.is_err()
                && early
                && Some(&k) < labels.last()
                && let Some(before) = before.take()
            {
                // (the script ends before the second label)
                before.back();
            }
            done?;
        }
        Ok(())
    }

    /// The last lines.
    fn end(&self, f: &mut Frame) {
        let reproduce = f.p.mode().reproduce();
        let seconds = f.ended(Some(if reproduce { 50 } else { 60 }));
        if parts_of(seconds, 50) != parts_of(seconds, 60) {
            let told = ["minutes of 60 seconds", "minutes of 50 seconds"];
            f.p.note(&FS_1504, told[usize::from(reproduce)]);
        }
        let subject = self.o.subject.as_deref().unwrap_or_default();
        let text: [&[u8]; 4] = [b"tkmeditfv", subject, b"brain.finalsurfs.mgz", b"-defect"];
        crate::frame::line(f.p, &text);
        f.done();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(name: &str) -> Side {
        let file = |end: &str| format!("{name}.{end}").into_bytes();
        Side {
            surface: file("s"),
            defects: file("d"),
            points: file("p"),
            offset: b"7".to_vec(),
        }
    }

    fn commands(o: Options, segmentation: Option<&str>) -> Vec<String> {
        let work = Work {
            o,
            out: b"out".to_vec(),
            template: b"t".to_vec(),
            cortex: Cortex {
                segmentation: segmentation.map(|s| s.as_bytes().to_vec()),
                labels: [b"lh.label".to_vec(), b"rh.label".to_vec()],
            },
        };
        let text = |argv: &Vec<Vec<u8>>| String::from_utf8(argv.join(&b' ')).unwrap();
        work.steps().iter().map(text).collect()
    }

    /// The commands that FreeSurfer's script was seen to log.
    #[test]
    fn steps() {
        let both = Options {
            left: Some(side("l")),
            right: Some(side("r")),
            cortex: true,
            ..Options::default()
        };
        assert_eq!(
            commands(both, Some("aseg")),
            [
                "mri_label2label --label-cortex l.s aseg 0 lh.label",
                "mri_label2vol --defects l.s l.d t 7 0 out lh.label",
                "mris_defects_pointset -s l.s -d l.d -o l.p --label lh.label",
                "mri_label2label --label-cortex r.s aseg 0 rh.label",
                "mri_label2vol --defects r.s r.d out 7 1 out rh.label",
                "mris_defects_pointset -s r.s -d r.d -o r.p --label rh.label",
            ]
        );
        let right = Options {
            right: Some(side("r")),
            ..Options::default()
        };
        assert_eq!(
            commands(right, None),
            [
                "mri_label2vol --defects r.s r.d t 7 0 out",
                "mris_defects_pointset -s r.s -d r.d -o r.p"
            ]
        );
    }
}
