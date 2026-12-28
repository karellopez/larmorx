// SPDX-License-Identifier: Apache-2.0
//! `mri_add_new_tp` (`specs/freesurfer-small-scripts.md` §5): a time point added to a longitudinal base that is finished.
//! The script's programs are this crate's, run in this process with the script's lines around them.

use std::io::Write;

use larmorx_core::defects::{FS_2023, FS_2083, FS_2201, FS_2202};
use larmorx_fs_core::files::{is_separator, path_of};
use larmorx_fs_core::{Process, Stop};

use crate::mri_diff;
use crate::script::{Script, Through, reason};
use crate::transform::apart;

const USAGE: &[u8] = include_bytes!("mri_add_new_tp.help.txt");

fn there(name: &[u8]) -> bool {
    path_of(name).exists()
}

/// A message between two empty lines, and status 1.
fn refused(s: &mut Script, text: &[&[u8]]) -> Stop {
    s.line("");
    s.line([b"ERROR: ", &text.concat()[..]].concat());
    s.line("");
    Stop::Exit(1)
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let [_, base, point, ..] = argv else {
        p.put_out(USAGE);
        return Ok(1);
    };
    let mut s = Script::new(p);
    for name in ["FREESURFER_HOME", "SUBJECTS_DIR"] {
        if s.p.env.get(name).is_some() {
            continue;
        }
        if name == "FREESURFER_HOME" {
            if s.p.mode().fix() {
                continue;
            }
            s.p.note(&FS_2023, "the script asks for FREESURFER_HOME");
        }
        s.line("");
        s.line(format!("ERROR: environment variable {name} not set"));
        s.line("  this can be done by setting it in the shell before executing");
        s.line("");
        return Ok(1);
    }
    let folder = s.p.env.get("SUBJECTS_DIR").unwrap_or_default().to_vec();
    let folder = s.name(folder);
    if !path_of(&folder).is_dir() {
        return Err(refused(
            &mut s,
            &[b"SUBJECTS_DIR ", &folder, b" does not exist."],
        ));
    }
    s.line([b"INFO: SUBJECTS_DIR is ", &folder[..]].concat());
    let (base, point) = (plain(&mut s, base), plain(&mut s, point));
    let run = Run {
        base_folder: [&folder[..], b"/", &base].concat(),
        point_folder: [&folder[..], b"/", &point].concat(),
        folder,
        base,
        point,
    };
    run.work(&mut s)
}

/// A subject's name without the last separator that a folder's name completed by the shell has: FS-2201.
fn plain(s: &mut Script, name: &[u8]) -> Vec<u8> {
    let end = name
        .iter()
        .rposition(|&c| !is_separator(c))
        .map_or(0, |k| k + 1);
    if end == name.len() || end == 0 {
        return name.to_vec();
    }
    let fix = s.p.mode().fix();
    s.p.note(
        &FS_2201,
        if fix {
            "the name without its last /"
        } else {
            "the last / kept in the files' names"
        },
    );
    if fix {
        name[..end].to_vec()
    } else {
        name.to_vec()
    }
}

/// The two subjects.
struct Run {
    folder: Vec<u8>,
    base: Vec<u8>,
    point: Vec<u8>,
    base_folder: Vec<u8>,
    point_folder: Vec<u8>,
}

impl Run {
    /// The transform from a time point to the base, with the ending of its kind.
    fn transform(&self, point: &[u8], kind: &str) -> Vec<u8> {
        [
            &self.base_folder[..],
            b"/mri/transforms/",
            point,
            b"_to_",
            &self.base,
            kind.as_bytes(),
            b".lta",
        ]
        .concat()
    }

    fn volume(&self, folder: &[u8], name: &str) -> Vec<u8> {
        [folder, b"/mri/", name.as_bytes(), b".mgz"].concat()
    }

    fn work(&self, s: &mut Script) -> Result<i32, Stop> {
        if !there(&self.base_folder) {
            return Err(refused(s, &[b"cannot find ", &self.base_folder]));
        }
        if !there(&self.point_folder) {
            s.line("");
            s.line([b"ERROR: cannot find ", &self.point_folder[..]].concat());
            s.line("     Make sure, this time point is processed with recon-all");
            s.line("     cross sectionally before adding it to the base/template.");
            s.line("");
            return Ok(1);
        }
        let list = [&self.base_folder[..], b"/base-tps"].concat();
        let points = s.words_of(&list);
        let Some(first) = points.first() else {
            s.p.flush();
            s.p.put_err(b"BaseSubjsList: Subscript out of range.\n");
            return Ok(1);
        };
        let affine = there(&self.transform(first, "_affine"));
        if affine {
            s.line("INFO: Affine Base ");
        }
        let (norm, own) = (
            self.volume(&self.base_folder, "norm"),
            self.volume(&self.point_folder, "norm"),
        );
        if !there(&own) {
            return Err(refused(s, &[b"cannot find ", &own]));
        }
        if !there(&norm) {
            let fix = s.p.mode().fix();
            s.p.note(&FS_2083, if fix { "an error" } else { "not noticed" });
            if fix {
                return Err(refused(s, &[b"cannot find ", &norm]));
            }
        }
        if points.contains(&self.point) {
            return Err(refused(
                s,
                &[&self.point, b" already contained in base ", &self.base],
            ));
        }
        self.register(s, affine)?;
        let with = self.template(s, &points)?;
        self.compare(s, &norm, &with);
        self.finish(s, &list)
    }

    /// A registration of the new time point to the base.
    fn one(
        &self,
        s: &mut Script,
        volume: &str,
        kind: &str,
        more: &[&[u8]],
        failure: &str,
    ) -> Result<(), Stop> {
        let (own, to) = (
            self.volume(&self.point_folder, volume),
            self.volume(&self.base_folder, volume),
        );
        let lta = self.transform(&self.point, kind);
        let words = [
            &b"mri_robust_register"[..],
            b"--mov",
            &own,
            b"--dst",
            &to,
            b"--sat",
            b"4.685",
            b"--lta",
            &lta,
        ];
        run(s, &[&words[..], more].concat(), failure)
    }

    fn register(&self, s: &mut Script, affine: bool) -> Result<(), Stop> {
        const FAILED: &str = "error running mri_robust_register";
        if !affine {
            return self.one(s, "norm", "", &[], FAILED);
        }
        self.one(s, "norm", "_norm", &[], FAILED)?;
        let start = self.transform(&self.point, "_norm");
        self.one(
            s,
            "T1",
            "_affine",
            &[b"--ixform", &start, b"--affine"],
            &format!("{FAILED} --affine"),
        )?;
        let start = self.transform(&self.point, "_affine");
        self.one(
            s,
            "norm",
            "",
            &[b"--ixform", &start],
            &format!("{FAILED} fine tune"),
        )
    }

    /// The mean of all time points in the base's space, as it would be with the new one: its name.
    fn template(&self, s: &mut Script, points: &[Vec<u8>]) -> Result<Vec<u8>, Stop> {
        let (mut volumes, mut transforms) = (Vec::new(), Vec::new());
        for point in points {
            let volume = self.volume(&[&self.folder[..], b"/", point].concat(), "norm");
            if !there(&volume) {
                return Err(refused(s, &[b"cannot find ", &volume]));
            }
            volumes.push(volume);
            transforms.push(self.transform(point, ""));
        }
        volumes.push(self.volume(&self.point_folder, "norm"));
        transforms.push(self.transform(&self.point, ""));
        let with = [
            &self.base_folder[..],
            b"/mri/norm.with_",
            &self.point,
            b".mgz",
        ]
        .concat();
        let mut words: Vec<&[u8]> = vec![b"mri_robust_template", b"--mov"];
        words.extend(volumes.iter().map(Vec::as_slice));
        words.extend([&b"--template"[..], &with, b"--ixforms"]);
        words.extend(transforms.iter().map(Vec::as_slice));
        words.push(b"--noit");
        run(s, &words, "error running mri_robust_template")?;
        Ok(with)
    }

    /// How far the new mean is from the base's: the sum of the squared differences, kept in a file.
    fn compare(&self, s: &mut Script, norm: &[u8], with: &[u8]) {
        let words = [&b"mri_diff"[..], b"--pix-only", b"--ssd", norm, with];
        said(s, &words);
        let argv = words.map(<[u8]>::to_vec);
        let (_, out, err) = apart(s.p, |q| {
            q.progname.clone_from(&argv[0]);
            mri_diff::program(q, &argv)
        });
        s.p.flush();
        s.p.put_err(&err);
        let what = &b"sum of squared differences"[..];
        let sum = out
            .split(|&c| c == b'\n')
            .find(|line| line.windows(what.len()).any(|w| w == what))
            .and_then(|line| line.split(|&c| c == b' ').next())
            .unwrap_or_default()
            .to_vec();
        let file = [
            &self.base_folder[..],
            b"/mri/norm.with_",
            &self.point,
            b".ssd.txt",
        ]
        .concat();
        if let Err(e) = std::fs::write(path_of(&file), [&sum[..], b"\n"].concat()) {
            s.p.put_err(&[&file[..], b": ", reason(&e).as_bytes(), b".\n"].concat());
        }
        s.line(
            [
                b"Sum of squared differences to previous norm.mgz: ",
                &sum[..],
                b" ",
            ]
            .concat(),
        );
    }

    /// The inverse of the new transform, and the time point's name in the base's list (FS-2202: FreeSurfer writes it first).
    fn finish(&self, s: &mut Script, list: &[u8]) -> Result<i32, Stop> {
        let fix = s.p.mode().fix();
        if !fix {
            self.listed(s, list);
        }
        let forth = self.transform(&self.point, "");
        let back = [
            &self.base_folder[..],
            b"/mri/transforms/",
            &self.base,
            b"_to_",
            &self.point,
            b".lta",
        ]
        .concat();
        let words = [
            &b"mri_concatenate_lta"[..],
            b"-invert1",
            &forth,
            b"identity.nofile",
            &back,
        ];
        if alone(s, &words) != 0 {
            s.p.note(
                &FS_2202,
                if fix {
                    "the list of time points as it was"
                } else {
                    "the time point stays in the list"
                },
            );
            return Err(refused(s, &[b"error running mri_concatenate_lta"]));
        }
        if fix {
            self.listed(s, list);
        }
        s.line([b"Base patched to include new TP ", &self.point[..]].concat());
        s.line("You only need to rerun new TP long:");
        s.line(
            [
                b"recon-all -long ",
                &self.point[..],
                b" ",
                &self.base,
                b" -all",
            ]
            .concat(),
        );
        s.line("");
        Ok(0)
    }

    fn listed(&self, s: &mut Script, list: &[u8]) {
        let added = std::fs::OpenOptions::new()
            .append(true)
            .open(path_of(list))
            .and_then(|mut f| f.write_all(&[&self.point[..], b"\n"].concat()));
        if let Err(e) = added {
            s.p.put_err(&[list, b": ", reason(&e).as_bytes(), b".\n"].concat());
        }
    }
}

/// A command's line between two empty ones.
fn said(s: &mut Script, words: &[&[u8]]) {
    s.line("");
    s.line(words.join(&b' '));
    s.line("");
}

/// A program run with its own two streams: its status. (Outside a pipe the shell's line about a crash has no blank at
/// its end.)
fn alone(s: &mut Script, words: &[&[u8]]) -> i32 {
    let (status, out, mut err) = apart(s.p, |q| Script::new(q).quietly(words, Through::Output));
    for text in [&b"Segmentation fault \n"[..], b"Abort \n"] {
        if err.ends_with(text) {
            err.truncate(err.len() - 2);
            err.push(b'\n');
        }
    }
    s.p.put_out(&out);
    s.p.flush();
    s.p.put_err(&err);
    status
}

/// A command said and run; its failure ends the script.
fn run(s: &mut Script, words: &[&[u8]], failure: &str) -> Result<(), Stop> {
    said(s, words);
    if alone(s, words) != 0 {
        return Err(refused(s, &[failure.as_bytes()]));
    }
    Ok(())
}
