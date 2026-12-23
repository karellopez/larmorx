// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all's volumes of the cortex and its statistics (`scripts/recon-all` 4820-5382): the curvatures'
//! (`-curvstats`), the cortical ribbon (`-cortribbon`), two more parcellations (`-cortparc2`,
//! `-cortparc3`), the contrast at the grey matter's edge (`-pctsurfcon`), the last segmentation
//! (`-hyporelabel`, `-apas2aseg`) and the ones with the parcels of the cortex and of the white matter
//! (`-aparc2aseg`, `-wmparc`), and the tables of all of them (`-parcstats`, `-parcstats2`,
//! `-parcstats3`, `-segstats`, `-aparc+aseg-stats`).

use larmorx_core::defects::FS_1836;
use larmorx_freesurfer_volumes::script::Flow;

use super::Recon;
use super::engine::{Timed, Title, words};
use super::hemispheres::Each;

const TITLE: Title = Title::Parcellation;

/// A volume with the parcels of the surfaces: what it is made from and how.
struct Parcels<'a> {
    to: String,
    from: &'a str,
    /// What the parcels go into (`--label-cortex`, `--label-wm`).
    what: &'a str,
    /// The parcellation, and the first label of each hemisphere.
    parcellation: String,
    first: [&'a str; 2],
    /// The name of its expert options.
    key: String,
    /// The line when it needs no update.
    otherwise: String,
}

impl Recon<'_, '_> {
    /// `-curvstats`.
    pub(super) fn curvature_table(&mut self) -> Flow {
        if !self.v.on("DoCurvStats") {
            return Ok(());
        }
        let folder = self.of_subject("surf");
        for hemi in self.hemispheres() {
            self.title_as(Title::Below, &format!("Curvature Stats {hemi}"));
            self.cd(&folder)?;
            self.folder();
            let mut c = words(&format!(
                "mris_curvature_stats -m --writeCurvatureFiles -G -o ../stats/{hemi}.curv.stats -F smoothwm"
            ));
            c.extend(self.expert("mris_curvature_stats"));
            c.push(self.v.text("subjid"));
            c.extend([hemi.as_str(), "curv", "sulc"].map(str::to_owned));
            self.step(Timed::Asked, c)?;
            self.sh.rm_f(".xdebug_mris_curvature_stats");
            self.touched(&format!("{hemi}.curvstats.touch"))?;
        }
        Ok(())
    }

    /// `-cortribbon`: `ribbon.mgz`.
    pub(super) fn ribbon(&mut self) -> Flow {
        if !self.v.on("DoCortRibbonVolMask") {
            return Ok(());
        }
        self.title("Cortical ribbon mask");
        self.in_mri()?;
        let mut c = words(
            "mris_volmask --aseg_name aseg.presurf --label_left_white 2 --label_left_ribbon 3 \
             --label_right_white 41 --label_right_ribbon 42 --save_ribbon --parallel",
        );
        self.hemisphere_flags(&mut c, "--lh-only", "--rh-only");
        c.extend(self.expert("mris_volmask"));
        c.push(self.v.text("subjid"));
        self.folder();
        self.step(Timed::Asked, c)?;
        self.touched("cortical_ribbon.touch")
    }

    /// `-cortparc2`, `-cortparc3`: the parcellations of Destrieux and of Desikan, Killiany and Tourville.
    pub(super) fn more_parcellations(&mut self) -> Flow {
        for (switch, title, atlas, name) in [
            (
                "DoCortParc2",
                "Cortical Parc 2",
                "DESTRIEUX_GCS",
                "DESTRIEUX_NAME",
            ),
            (
                "DoCortParc3",
                "Cortical Parc 3",
                "DKTATLAS_GCS",
                "DKTATLAS_NAME",
            ),
        ] {
            if !self.v.on(switch) {
                continue;
            }
            let step = Each {
                title,
                folder: "scripts",
                file: "mris_ca_label",
                touch: "aparc2.touch",
            };
            let name = format!("aparc.{}", self.v.text(name));
            self.each_with(&step, TITLE, false, |r, hemi| {
                r.parcelling(hemi, atlas, &name)
            })?;
        }
        Ok(())
    }

    /// `-pctsurfcon`.
    pub(super) fn contrast_table(&mut self) -> Flow {
        if !self.v.on("DoPctSurfCon") || self.v.on("DoCreateBaseSubj") {
            return Ok(());
        }
        let step = Each {
            title: "WM/GM Contrast",
            folder: "scripts",
            file: "pctsurfcon",
            touch: "pctsurfcon.touch",
        };
        self.each_with(&step, TITLE, false, |r, hemi| {
            // (the script reads the program's expert options and leaves them out: the program reads
            // the subject's file itself)
            r.expert("pctsurfcon");
            let mut c = words("pctsurfcon --s");
            c.extend([r.v.text("subjid"), format!("--{hemi}-only")]);
            c
        })
    }

    /// `-hyporelabel`: the dark voxels of the segmentation that are cortex.
    pub(super) fn dark_voxels(&mut self) -> Flow {
        if !self.v.on("DoRelabelHypos") {
            return Ok(());
        }
        self.title_as(TITLE, "Relabel Hypointensities");
        self.in_mri()?;
        self.folder();
        let mut c = words("mri_relabel_hypointensities");
        c.extend(self.expert("mri_relabel_hypointensities"));
        self.hemisphere_flags(&mut c, "-lh", "-rh");
        if self.v.on("NoWMSA") {
            c = words("cp aseg.presurf.mgz aseg.presurf.hypos.mgz");
        } else {
            c.extend(words("aseg.presurf.mgz ../surf aseg.presurf.hypos.mgz"));
        }
        self.step(Timed::Asked, c)?;
        self.touched("relabelhypos.touch")
    }

    /// The options of `mri_surf2volseg` for each hemisphere of the call, and the files they name; `parcels`: the
    /// parcellation's file and the first label of each hemisphere.
    fn cortex_of(
        &self,
        c: &mut Vec<String>,
        sources: &mut Vec<String>,
        parcels: Option<(&str, [&str; 2])>,
    ) {
        let (labels, surfaces) = (self.v.text("ldir"), self.v.text("sdir"));
        for (k, (hemi, other)) in [("lh", "RHonly"), ("rh", "LHonly")].iter().enumerate() {
            if self.v.on(other) {
                continue;
            }
            if let Some((name, first)) = parcels {
                let f = format!("{labels}/{hemi}.{name}.annot");
                c.extend([format!("--{hemi}-annot"), f.clone(), first[k].to_owned()]);
                sources.push(f);
            }
            for (option, f) in [
                ("cortex-mask", format!("{labels}/{hemi}.cortex.label")),
                ("white", format!("{surfaces}/{hemi}.white")),
                ("pial", format!("{surfaces}/{hemi}.pial")),
            ] {
                c.extend([format!("--{hemi}-{option}"), f.clone()]);
                sources.push(f);
            }
        }
        self.hemisphere_flags(c, "--lh", "--rh");
    }

    /// Runs `mri_surf2volseg`'s command when its volume is missing or old.
    fn volume_of_surfaces(
        &mut self,
        c: Vec<String>,
        to: &str,
        sources: &[String],
        otherwise: &str,
    ) -> Flow {
        let sources: Vec<&str> = sources.iter().map(String::as_str).collect();
        if !self.needs_update(to, &sources) {
            self.log("LF", otherwise);
            return Ok(());
        }
        self.step(Timed::Asked, c)?;
        self.touched("apas2aseg.touch")
    }

    /// `-apas2aseg`: `aseg.mgz`, the segmentation with the cortex of the surfaces.
    pub(super) fn last_segmentation(&mut self) -> Flow {
        if !self.v.on("DoAPas2ASeg") {
            return Ok(());
        }
        self.title_as(TITLE, "APas-to-ASeg");
        self.in_mri()?;
        self.folder();
        let mut c = words("mri_surf2volseg --o aseg.mgz --i aseg.presurf.hypos.mgz");
        c.push("--fix-presurf-with-ribbon".into());
        c.push(format!("{}/ribbon.mgz", self.v.text("mdir")));
        c.extend(["--threads".into(), self.threads()]);
        let mut sources = vec!["aseg.presurf.hypos.mgz".to_owned()];
        self.cortex_of(&mut c, &mut sources, None);
        c.extend(self.expert("mri_surf2volseg-aseg"));
        self.volume_of_surfaces(c, "aseg.mgz", &sources, "Updated not needed forf aseg.mgz")
    }

    /// The volumes every table gives beside its own numbers.
    pub(super) fn brain_volumes(&mut self) -> Flow {
        let tables = [
            "DoSegStats",
            "DoParcStats",
            "DoParcStats2",
            "DoParcStats3",
            "DoWMParc",
        ];
        if !self.v.any(&tables) || self.v.any(&["LHonly", "RHonly"]) {
            return Ok(());
        }
        let mut c = words("mri_brainvol_stats --subject");
        c.push(self.v.text("subjid"));
        self.step(Timed::Asked, c)
    }

    /// `-aparc2aseg`: the segmentation with the parcels of the cortex, one volume a parcellation.
    pub(super) fn segmentation_of_cortex(&mut self) -> Flow {
        if !self.v.on("DoAParc2ASeg") {
            return Ok(());
        }
        self.in_mri()?;
        let [destrieux, dkt] =
            ["DESTRIEUX_NAME", "DKTATLAS_NAME"].map(|n| format!("aparc.{}", self.v.text(n)));
        for (name, first) in [
            ("aparc".to_owned(), ["1000", "2000"]),
            (destrieux, ["11100", "12100"]),
            (dkt, ["1000", "2000"]),
        ] {
            self.title_as(TITLE, &format!("AParc-to-ASeg {name}"));
            self.folder();
            self.with_parcels(&Parcels {
                to: format!("{name}+aseg.mgz"),
                from: "aseg.mgz",
                what: "--label-cortex",
                first,
                key: format!("mri_surf2volseg-{name}+aseg"),
                otherwise: format!("Updated not needed forf {name}+aseg.mgz"),
                parcellation: name,
            })?;
        }
        Ok(())
    }

    fn with_parcels(&mut self, p: &Parcels) -> Flow {
        let mut c = words(&format!(
            "mri_surf2volseg --o {} {} --i {} --threads",
            p.to, p.what, p.from
        ));
        c.push(self.threads());
        let mut sources = vec![p.from.to_owned()];
        self.cortex_of(&mut c, &mut sources, Some((&p.parcellation, p.first)));
        c.extend(self.expert(&p.key));
        self.volume_of_surfaces(c, &p.to, &sources, &p.otherwise)
    }

    /// `-wmparc`: the white matter by the nearest parcel, and its table.
    pub(super) fn segmentation_of_white(&mut self) -> Flow {
        if !self.v.on("DoWMParc") {
            return Ok(());
        }
        self.title_as(TITLE, "WMParc");
        self.in_mri()?;
        self.folder();
        self.with_parcels(&Parcels {
            to: "wmparc.mgz".into(),
            from: "aparc+aseg.mgz",
            what: "--label-wm",
            parcellation: "aparc".into(),
            first: ["3000", "4000"],
            key: "mri_surf2volseg-wmparc".into(),
            otherwise: "Updated not needed for wmparc.mgz".into(),
        })?;
        let other = self.v.words("xopts").to_vec();
        let dir = self.v.text("subjdir");
        self.cd(&dir)?;
        let mut c = words("mri_segstats");
        self.long_seed(&mut c);
        c.extend(words(
            "--seg mri/wmparc.mgz --sum stats/wmparc.stats --pv mri/norm.mgz --excludeid 0 --brainmask \
             mri/brainmask.mgz --in mri/norm.mgz --in-intensity-name norm --in-intensity-units MR --subject",
        ));
        c.push(self.v.text("subjid"));
        c.push("--surf-wm-vol".into());
        c.push("--ctab".into());
        c.push(format!("{}/WMParcStatsLUT.txt", self.home()));
        self.head_size(&mut c, "");
        self.no_global(&mut c, "--no-global-stats");
        // the script gives the table's program the options of the volume's, after it has printed the command
        let own = self.expert("mri_segstats");
        let given = if self.sh.reproduce() {
            self.command(c.clone());
            c.extend(other.clone());
            self.v.put("cmd", c);
            other.clone()
        } else {
            c.extend(own.clone());
            self.command(c);
            own.clone()
        };
        if own != other {
            let list = given.join(" ");
            let how = if self.sh.reproduce() {
                "as in FreeSurfer: those of mri_surf2volseg-wmparc"
            } else {
                "its own; FreeSurfer gives it those of mri_surf2volseg-wmparc"
            };
            self.sh.notice(
                &FS_1836,
                format!(
                    "recon-all: the expert options of mri_segstats for wmparc.stats ({list}): {how}"
                ),
            );
        }
        self.go(Timed::Asked)?;
        self.touched("wmaparc.stats.touch")
    }

    /// `--seed <number>`.
    fn long_seed(&self, c: &mut Vec<String>) {
        if self.v.on("NoRandomness") {
            c.push("--seed".into());
            c.extend_from_slice(self.v.words("RngSeed"));
        }
    }

    /// The size of the head: from the Talairach transform, and the network's.
    fn head_size(&mut self, c: &mut Vec<String>, before: &str) {
        if self.sh.exists("mri/transforms/talairach.xfm") {
            c.push("--etiv".into());
        } else {
            self.log_text(
                "LF",
                &format!(
                    "{before}INFO: mri_segstats will not calculate eTIV\n      due to missing talairach.xfm file\n"
                ),
            );
        }
        let network = self.of_subject("stats/synthseg.tiv.dat");
        if self.sh.exists(&network) {
            c.extend(["--stiv".into(), network]);
        }
    }

    /// The volumes of the whole brain are not one hemisphere's.
    pub(super) fn no_global(&self, c: &mut Vec<String>, flag: &str) {
        if self.v.any(&["LHonly", "RHonly"]) {
            c.push(flag.into());
        }
    }

    /// `-parcstats`, `-parcstats2`, `-parcstats3`: the parcels' area, volume, thickness and curvature.
    pub(super) fn parcel_tables(&mut self) -> Flow {
        if self.v.on("DoParcStats") {
            let step = Each {
                title: "Parcellation Stats",
                folder: "scripts",
                file: "mris_anatomical_stats",
                touch: "aparcstats.touch",
            };
            self.each_of(&step, TITLE, &["white", "pial"], |r, hemi, surface| {
                let end = if surface == "pial" { ".pial" } else { "" };
                let stats = format!("../stats/{hemi}.aparc{end}.stats");
                r.parcel_table(hemi, "aparc", "aparc.annot", &stats, surface)
            })?;
        }
        for (switch, n, name) in [
            ("DoParcStats2", 2, "DESTRIEUX_NAME"),
            ("DoParcStats3", 3, "DKTATLAS_NAME"),
        ] {
            if !self.v.on(switch) {
                continue;
            }
            let step = Each {
                title: &format!("Parcellation Stats {n}"),
                folder: "scripts",
                file: "mris_anatomical_stats",
                touch: &format!("aparcstats{n}.touch"),
            };
            let name = self.v.text(name);
            self.each_with(&step, TITLE, false, |r, hemi| {
                let stats = format!("../stats/{hemi}.aparc.{name}.stats");
                let (annot, table) = (format!("aparc.{name}"), format!("aparc.annot.{name}"));
                r.parcel_table(hemi, &annot, &table, &stats, "white")
            })?;
        }
        Ok(())
    }

    fn parcel_table(
        &mut self,
        hemi: &str,
        annot: &str,
        table: &str,
        stats: &str,
        surface: &str,
    ) -> Vec<String> {
        let expert = self.expert("mris_anatomical_stats");
        let mut c = words("mris_anatomical_stats");
        c.extend_from_slice(self.v.words("TH3Opt"));
        c.push("-mgz".into());
        self.no_global(&mut c, "-noglobal");
        if self.v.on("UseAseg") {
            c.push("-cortex".into());
            c.push(format!("../label/{hemi}.cortex.label"));
        }
        c.extend(words(&format!(
            "-f {stats} -b -a ../label/{hemi}.{annot}.annot -c ../label/{table}.ctab"
        )));
        c.extend(expert);
        c.extend([self.v.text("subjid"), hemi.into(), surface.into()]);
        c
    }

    /// `-segstats`: `aseg.stats`.
    pub(super) fn segmentation_table(&mut self) -> Flow {
        if !self.v.on("DoSegStats") {
            return Ok(());
        }
        self.title("ASeg Stats");
        let dir = self.v.text("subjdir");
        self.cd(&dir)?;
        self.folder();
        let expert = self.expert("mri_segstats");
        let gii = self.sh.var("FS_GII").unwrap_or_default();
        let mut c = words("mri_segstats");
        self.long_seed(&mut c);
        c.extend(words(
            "--seg mri/aseg.mgz --sum stats/aseg.stats --pv mri/norm.mgz --empty --brainmask mri/brainmask.mgz \
             --brain-vol-from-seg --excludeid 0 --excl-ctxgmwm",
        ));
        if self.sh.exists("mri/ribbon.mgz") {
            c.push("--supratent".into());
        } else {
            self.log_text(
                "LF",
                "\nINFO: mri_segstats will not calculate Supratentorial\n      due to missing ribbon.mgz file\n",
            );
        }
        c.extend(words(
            "--subcortgray --in mri/norm.mgz --in-intensity-name norm --in-intensity-units MR",
        ));
        self.head_size(&mut c, "\n");
        let both = |r: &Self, name: &str| {
            ["lh", "rh"]
                .iter()
                .all(|h| r.sh.exists(&format!("surf/{h}.{name}{gii}")))
        };
        let missing = if !both(self, "white") {
            Some("white")
        } else {
            c.push("--surf-wm-vol".into());
            if both(self, "pial") {
                c.extend(words("--surf-ctx-vol --totalgray"));
                None
            } else {
                Some("pial")
            }
        };
        if let Some(name) = missing {
            self.log_text(
                "SF LF CF",
                &format!("\nINFO: ?h.{name}{gii} surfaces not available to mri_segstats.\n\n"),
            );
        }
        if both(self, "orig.nofix") {
            c.push("--euler".into());
        }
        c.push("--ctab".into());
        c.push(format!("{}/ASegStatsLUT.txt", self.home()));
        c.extend(["--subject".into(), self.v.text("subjid")]);
        c.extend(expert);
        self.no_global(&mut c, "--no-global-stats");
        self.step(Timed::Asked, c)?;
        self.touched("segstats.touch")
    }

    /// `-aparc+aseg-stats`.
    pub(super) fn cortex_segmentation_table(&mut self) -> Flow {
        if !self.v.on("DoAParcASegStats") {
            return Ok(());
        }
        self.title("AParcASeg Stats");
        let dir = self.v.text("subjdir");
        self.cd(&dir)?;
        let expert = self.expert("mri_segstats");
        let mut c = words("mri_segstats");
        self.long_seed(&mut c);
        c.extend(words(
            "--seg mri/aparc+aseg.mgz --sum stats/aparc+aseg.stats --pv mri/norm.mgz --excludeid 0 --ctab-default \
             --empty --brain-vol-from-seg --brainmask mri/brainmask.mgz --in mri/norm.mgz --in-intensity-name \
             norm --in-intensity-units MR --subject",
        ));
        c.push(self.v.text("subjid"));
        self.head_size(&mut c, "");
        c.extend(expert);
        self.no_global(&mut c, "--no-global-stats");
        self.folder();
        self.step(Timed::Asked, c)?;
        self.touched("aparc+aseg.stats.touch")
    }
}
