// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `avi2talxfm` (`scripts/avi2talxfm`, queue item 3.6-20): the voxel-to-voxel transform of the
//! Talairach registration made a scanner-to-Talairach transform (`talairach.xfm`): `avi2talxfm
//! <input volume> <target volume> <vox2vox file> <output>`: target vox2ras x inverse(vox2vox) x
//! inverse(input vox2ras), by `mri_info --vox2ras` and `mri_matrix_multiply -fsl` in a temporary
//! folder; the first three rows written as a MINC transform. FreeSurfer's script, in tcsh; the
//! program that makes the voxel-to-voxel transform is not in this package.
//!
//! The programs run in this process ([`larmorx_freesurfer_volumes::script::Sh`]); the notices of a
//! file name tcsh would read again are its FS-1277. A vox2vox file that cannot be read: FS-1678
//! (`mri_matrix_multiply`'s: with `reproduce` a wrong transform is written).

pub mod main {
    use std::io::Write;

    use larmorx_freesurfer_core::run::{Program, Settings};
    use larmorx_freesurfer_volumes::script::{Flow, Log, Sh};

    use crate::mri_matrix_multiply;

    /// The script's name.
    pub const NAME: &str = "avi2talxfm";

    /// The programs the script runs that this crate holds.
    const OWN: &[Program] = &[Program {
        name: mri_matrix_multiply::main::NAME,
        run: mri_matrix_multiply::main::run,
    }];

    /// `avi2talxfm`'s entry point.
    pub fn run(
        args: &[String],
        settings: &Settings,
        out: &mut dyn Write,
        err: &mut dyn Write,
    ) -> u8 {
        let mut sh = Sh::new(NAME, settings, out, err);
        let status = match main(&mut sh, args) {
            Ok(()) => 0,
            Err(s) => s,
        };
        sh.finish(status)
    }

    /// A program run with its output on the script's; its status.
    fn command(sh: &mut Sh, prog: &str, args: &[&str]) -> u8 {
        let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        let settings = Settings {
            threads: sh.threads,
            mode: sh.g.notices.mode(),
            env: sh.env.clone(),
            dir: Some(sh.pwd().into()),
        };
        let programs = [OWN, larmorx_freesurfer_volumes::PROGRAMS];
        let p = programs
            .iter()
            .flat_map(|t| t.iter())
            .find(|p| p.name == prog);
        let p = p.expect("a program of this package");
        let status = (p.run)(&args, &settings, &mut *sh.out, &mut *sh.err);
        let _ = sh.out.flush();
        let _ = sh.err.flush();
        status
    }

    /// The script.
    fn main(sh: &mut Sh, args: &[String]) -> Flow {
        let [input, target, vox2vox, output] = args else {
            sh.say("av2talxfm InVol Targ Vox2Vox XFMOut");
            return Err(1);
        };
        for (what, name) in [
            ("the input volume", input),
            ("the target volume", target),
            ("the vox2vox file", vox2vox),
            ("the output", output),
        ] {
            sh.check_name(what, name);
        }
        let base = sh.env.get("FS_TMPDIR").cloned();
        let tmp = match base {
            Some(b) => sh.fs_temp_dir(&b.to_string_lossy()).1,
            None => {
                let mut buf = Vec::new();
                let settings = Settings {
                    threads: sh.threads,
                    mode: sh.g.notices.mode(),
                    env: sh.env.clone(),
                    dir: Some(sh.pwd().into()),
                };
                crate::fs_temp_dir::main::run(&[], &settings, &mut buf, &mut *sh.err);
                String::from_utf8_lossy(&buf).trim_end().to_owned()
            }
        };
        let file = |n: &str| format!("{tmp}/{n}.fsl");
        let (st, si, v, x) = (file("St"), file("Si"), file("V"), file("X"));
        command(sh, "mri_info", &["--vox2ras", "--o", &st, target]);
        command(sh, "mri_info", &["--vox2ras", "--o", &si, input]);
        // `cat $Vox2Vox | grep -v \\# > $V`
        let (_, text) = sh.cat(vox2vox);
        let mut kept = Vec::new();
        for l in text.split_inclusive(|&b| b == b'\n') {
            if !l.contains(&b'#') {
                kept.extend_from_slice(l);
                if !l.ends_with(b"\n") {
                    kept.push(b'\n');
                }
            }
        }
        let _ = std::fs::write(sh.path(&v), kept);
        let words = ["-fsl", "-im", &st, "-iim", &v, "-iim", &si, "-om", &x];
        if command(sh, mri_matrix_multiply::main::NAME, &words) != 0 {
            return Err(1);
        }
        sh.rm_f(output);
        let lf = Log {
            name: output.clone(),
            fixed: None,
        };
        for l in [
            "MNI Transform File",
            "% avi2talxfm",
            "",
            "Transform_Type = Linear;",
            "Linear_Transform = ",
        ] {
            sh.append_say(&lf, l)?;
        }
        let rows = std::fs::read(sh.path(&x)).unwrap_or_default();
        for (n, l) in String::from_utf8_lossy(&rows).lines().take(3).enumerate() {
            let end = if n == 2 { ";" } else { "" };
            sh.append_say(&lf, &format!("{l}{end}"))?;
        }
        sh.rm_r(&tmp);
        sh.say("avi2talxfm done");
        Ok(())
    }
}
