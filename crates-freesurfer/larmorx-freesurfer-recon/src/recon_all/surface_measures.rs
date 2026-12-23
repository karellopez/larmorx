// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! What recon-all measures on the finished surfaces (`scripts/recon-all` 4744-4818): the curvature and
//! the area of the white and the pial surface, the thickness between them, the area half-way and the
//! volume. No switch asks for it: every call does it for the surfaces that are there, whenever they
//! are newer than their measures.

use larmorx_freesurfer_volumes::script::Flow;

use super::Recon;
use super::engine::{Timed, words};

impl Recon<'_, '_> {
    /// The measures of each hemisphere of the call.
    pub(super) fn surface_measures(&mut self) -> Flow {
        let mri = self.v.text("mdir");
        self.cd(&mri)?;
        let gii = self.sh.var("FS_GII").unwrap_or_default();
        for hemi in self.v.words("hemilist").to_vec() {
            let of = |name: &str| format!("../surf/{hemi}.{name}{gii}");
            for surface in ["white", "pial"] {
                let from = of(surface);
                if !self.sh.exists(&from) {
                    continue;
                }
                for measure in ["curv", "area"] {
                    let to = of(&if surface == "pial" {
                        format!("{measure}.pial")
                    } else {
                        measure.to_owned()
                    });
                    self.measure_title(&format!("{surface} {measure} {hemi}"));
                    let mut c = words(&format!("mris_place_surface --{measure}-map {from}"));
                    if measure == "curv" {
                        c.extend(words("2 10"));
                    }
                    c.push(to.clone());
                    c.extend(self.expert(&format!("{surface}{measure}")));
                    self.measure_place();
                    self.plain_command("LF CF", c);
                    self.measured(&[(&to, &[&from])])?;
                }
            }
            let (white, pial) = (of("white"), of("pial"));
            if !self.sh.exists(&white) || !self.sh.exists(&pial) {
                continue;
            }
            self.measure_title(&format!("thickness {hemi}"));
            let to = of("thickness");
            self.measure_place();
            self.plain_command(
                "LF CF",
                words(&format!(
                    "mris_place_surface --thickness {white} {pial} 20 5 {to}"
                )),
            );
            self.measured(&[(&to, &[&pial, &white])])?;
            self.measure_title(&format!("area and vertex vol {hemi}"));
            self.measure_place();
            let mut c = words("vertexvol --s");
            c.push(self.v.text("subjid"));
            c.extend([format!("--{hemi}"), "--th3".into()]);
            c.extend(self.expert("vertexvol"));
            self.v.put("cmd", c);
            self.measured(&[
                (&of("area.mid"), &[&of("area"), &of("area.pial")]),
                (&of("volume"), &[&pial, &white]),
            ])?;
        }
        Ok(())
    }

    /// `#@# <what> <date>`, without a rule above it.
    fn measure_title(&mut self, what: &str) {
        let line = format!("#@# {what} {}", self.sh.date());
        self.log("SF LF CF", &line);
    }

    /// `cd <folder>`, as a line for who reads the commands.
    fn measure_place(&mut self) {
        let line = format!("cd {}", self.sh.pwd());
        self.log("LF CF", &line);
    }

    /// Runs the command when one of its results (each with its sources) is missing or old.
    fn measured(&mut self, made: &[(&String, &[&String])]) -> Flow {
        let mut needed = false;
        for (to, from) in made {
            let from: Vec<&str> = from.iter().map(|f| f.as_str()).collect();
            needed |= self.needs_update(to, &from);
        }
        if needed {
            return self.go(Timed::Asked);
        }
        self.log("LF CF", "   Update not needed");
        Ok(())
    }
}
