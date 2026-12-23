// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's steps before the Talairach registration (`scripts/recon-all` 1611-1736): the volumes
//! FreeSurfer 8's networks make from `orig.mgz` (`-synthstrip`, `-synthseg` and the flags that need it,
//! `-samseg`), the intracranial volume taken from the second, a mask of the user's for the
//! registrations to the atlas (`-emregmask`), and an image without the face (`-deface`).

use larmorx_core::defects::FS_1822;
use larmorx_freesurfer_volumes::script::Flow;

use super::Recon;
use super::engine::{Timed, words};
use crate::common::write_file;

impl Recon<'_, '_> {
    /// `-synthstrip`: the brain mask of a network.
    pub(super) fn synthstrip(&mut self) -> Flow {
        let to = format!("{}/synthstrip.mgz", self.v.text("mdir"));
        self.v.one("synthstrip", to.as_str());
        let orig = self.v.text("origvol");
        if !self.v.on("SynthStrip") || !self.needs_update(&to, &[&orig]) {
            return Ok(());
        }
        let expert = self.expert("synthstrip");
        let mut c = words("mri_synthstrip --threads");
        c.extend([self.threads(), "-i".into(), orig, "-o".into(), to]);
        if self.v.on("UseGPU") {
            c.push("--gpu".into());
        }
        c.extend(expert);
        self.step(Timed::Asked, c)
    }

    /// `-synthseg` (its segmentation stands for the atlas's), `-cblum-from-synthseg`,
    /// `-synthseg-for-surf`, `-fix-vsinus`: the segmentation of a network.
    pub(super) fn synthseg(&mut self) -> Flow {
        let to = self.of_subject("mri/synthseg.rca.mgz");
        let csv = self.of_subject("stats/synthseg.vol.csv");
        self.v.one("synthseg", to.as_str());
        self.v.one("synthsegcsv", csv.as_str());
        let asked = [
            "UseSynthSeg",
            "CblumFromSynthSeg",
            "SynthSegForSurf",
            "FixVSinus",
        ];
        if self.v.any(&asked) {
            let orig = self.of_subject("mri/orig.mgz");
            self.v.one("origvol", orig.as_str());
            if self.needs_update(&to, &[&orig]) {
                let expert = self.expert("synthseg");
                let mut c = words("mri_synthseg --i");
                c.extend([orig, "--o".into(), to]);
                c.extend(["--threads".into(), self.threads()]);
                c.extend(["--vol".into(), csv.clone()]);
                c.extend(words("--keepgeom --addctab"));
                c.extend(expert);
                if !self.v.on("UseGPU") {
                    c.push("--cpu".into());
                }
                self.step(Timed::Asked, c)?;
                if self.v.on("RunIt") && !self.v.any(&["CblumFromSynthSeg", "SynthSegForSurf"]) {
                    let mri = self.of_subject("mri");
                    self.sh.pushd(&mri, true)?;
                    self.link("synthseg.rca.mgz", "aseg.auto_noCCseg.mgz");
                    self.sh.popd(true)?;
                }
            }
        }
        self.intracranial_volume(&csv)
    }

    /// The intracranial volume of the network's table in a file of its own, whenever there is a table.
    fn intracranial_volume(&mut self, csv: &str) -> Flow {
        if !self.sh.exists(csv) {
            return Ok(());
        }
        let args = ["--csv", csv, "--f", "total intracranial"].map(str::to_owned);
        let settings = self.sh.settings();
        let mut out = Vec::new();
        crate::csvprint::run(&args, &settings, &mut out, &mut *self.sh.err);
        let to = self.of_subject("stats/synthseg.tiv.dat");
        write_file(self.sh, &to, &String::from_utf8_lossy(&out))
    }

    /// `-samseg`: the segmentation of `samseg`, in recon-all's form.
    pub(super) fn samseg(&mut self) -> Flow {
        if !self.v.on("UseSamseg") {
            return Ok(());
        }
        let orig = self.of_subject("mri/orig.mgz");
        self.v.one("origvol", orig.as_str());
        let dir = self.of_subject("mri/samseg.rca");
        if self.needs_update(&format!("{dir}/seg.mgz"), &[&orig]) {
            let expert = self.expert("samseg");
            let mut c = words("samseg --t1w");
            c.push(orig);
            c.extend(words("--refmode t1w --o"));
            c.extend([dir.clone(), "--threads".into(), self.threads()]);
            c.push("--hires".into());
            c.extend(expert);
            self.step(Timed::Asked, c)?;
        }
        let mut c = words("samseg2recon --s");
        c.push(self.v.text("subjid"));
        c.extend(["--samseg".into(), dir, "--from-recon-all".into()]);
        if self.v.on("ForceUpdate") {
            // (the script leaves the dashes out, and samseg2recon refuses the word)
            let (flag, how) = if self.sh.reproduce() {
                ("force-update", "as in FreeSurfer")
            } else {
                ("--force-update", "FreeSurfer's script: force-update")
            };
            self.sh.notice(
                &FS_1822,
                format!("recon-all: samseg2recon gets {flag} ({how})"),
            );
            c.push(flag.into());
        }
        let expert = self.expert("samseg2recon");
        let mask = self.v.text("synthstrip");
        if self.sh.exists(&mask) {
            c.extend(["--m".into(), mask]);
        }
        c.extend(expert);
        self.step(Timed::Asked, c)
    }

    /// `-emregmask`: the user's mask on the grid of `orig.mgz`, for the registration to the atlas.
    pub(super) fn atlas_mask(&mut self) -> Flow {
        if self.v.words("EMRegMaskArg").is_empty() {
            return Ok(());
        }
        let mut c = words("mri_vol2vol --mov");
        c.extend_from_slice(self.v.words("EMRegMaskArg"));
        c.extend(["--targ".into(), self.of_subject("mri/orig.mgz")]);
        c.extend(words("--regheader --interp nearest --o"));
        c.push(self.of_subject("mri/extern.emreg.mask.mgz"));
        self.step(Timed::Asked, c)?;
        self.v.one("EMRegMask", "extern.emreg.mask.mgz");
        Ok(())
    }

    /// `-deface`.
    pub(super) fn deface(&mut self) -> Flow {
        if !self.v.on("DoDeface") {
            return Ok(());
        }
        self.title("Deface");
        self.in_mri()?;
        let average = format!("{}/average", self.home());
        let mut c = words("mri_deface orig.mgz");
        c.push(format!("{average}/{}", self.v.text("brain_template")));
        c.push(format!("{average}/{}", self.v.text("face_template")));
        c.push("orig_defaced.mgz".into());
        self.step(Timed::Asked, c)?;
        let f = format!("{}/deface.touch", self.v.text("touchdir"));
        self.touch(&f);
        Ok(())
    }
}
