// SPDX-License-Identifier: Apache-2.0
//! `--sum`: the table of the clusters (spec §6.1).

use larmorx_core::math::Libm;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::sse::{mul64, widen};
use larmorx_fs_core::{Process, system};
use larmorx_fs_surf::Surface;

use super::options::{Options, sign_name};
use super::{Found, Run};
use crate::clusters::Cluster;
use crate::speech::number;

/// The lines of a text, one after the other.
#[derive(Default)]
struct Lines(Vec<u8>);

impl Lines {
    fn add(&mut self, what: &str, v: &[u8]) {
        self.0.extend(b"# ");
        self.0.extend(what.bytes());
        self.0.extend(v);
        self.0.push(b'\n');
    }

    fn count(&mut self, what: &str, v: usize) {
        self.add(what, v.to_string().as_bytes());
    }

    fn flag(&mut self, what: &str, v: bool) {
        self.count(what, usize::from(v));
    }

    fn real(&mut self, what: &str, format: &[u8], v: f64) {
        self.add(what, &sprintf_f64(format, v));
    }
}

impl Run<'_> {
    /// The whole table.
    pub(super) fn table(&mut self, clusters: &[Cluster], found: &Found) -> Vec<u8> {
        let mut t = Lines::default();
        head(self.p, &mut t, self.o, &self.surface);
        search(self.p, &mut t, self.o, found, clusters.len());
        columns(&mut t, self.o);
        let libm = Libm::quiet(self.p.mode());
        for (k, c) in clusters.iter().enumerate() {
            row(&mut t.0, k, c, self.o, &libm);
            if let Some(a) = &self.annotation {
                let of = a.of.get(c.at).copied().unwrap_or(0);
                t.0.extend(b"  ");
                t.0.extend(self.p.annotation_to_name(of).0);
            }
            t.0.push(b'\n');
        }
        t.0
    }
}

/// The program, the machine, the inputs.
fn head(p: &mut Process, t: &mut Lines, o: &Options, s: &Surface) {
    t.add("Cluster Growing Summary (mri_surfcluster)", b"");
    t.add("8.2.0", b"");
    t.add("8.2.0", b"");
    let now = p.cur_time_stamp();
    t.add("CreationTime ", &now);
    t.add("cmdline ", &[&o.said[..], b" "].concat());
    t.add("cwd ", &system::working_directory().unwrap_or_default());
    t.add("sysname  ", &system::system_name());
    t.add("hostname ", &system::host_name().unwrap_or_default());
    t.add("machine  ", &system::machine_type());
    t.flag("FixVertexAreaFlag ", !o.halves);
    t.count("FixSurfClusterArea ", 1);
    t.add("", b"");
    let name = |n: &Option<Vec<u8>>| n.clone().unwrap_or_else(|| b"(null)".to_vec());
    t.add("Input      ", &name(&o.values));
    t.count("Frame Number      ", o.frame as usize);
    t.add("srcsubj ", &name(&o.subject));
    t.add("hemi ", &name(&o.hemisphere));
    t.add("surface ", &o.surface);
    t.add("group_avg_surface_area ", &number(widen(s.group_area)));
    t.flag("group_avg_vtxarea_loaded ", s.group_vertex_area.is_some());
    if let Some(a) = &o.annotation {
        t.add("annot ", a);
    }
    let subjects = p.env.get("SUBJECTS_DIR").unwrap_or_default();
    t.add("SUBJECTS_DIR ", subjects);
}

/// What was looked for, and where.
fn search(p: &mut Process, t: &mut Lines, o: &Options, found: &Found, clusters: usize) {
    if o.fdr > 0.0 {
        t.real("FDR ", b"%lf", o.fdr);
    }
    t.add("SearchSpace_mm2 ", &number(widen(found.area)));
    t.count("SearchSpace_vtx ", found.vertices);
    t.add("Bonferroni ", o.bonferroni.to_string().as_bytes());
    t.add("Minimum Threshold ", &number(found.threshold));
    if o.most < 0.0 {
        t.add("Maximum Threshold infinity", b"");
    } else {
        t.add("Maximum Threshold ", &number(o.most));
    }
    t.add("Threshold Sign    ", sign_name(o.sign));
    t.flag("AdjustThreshWhenOneTail ", o.adjust);
    if let Some(most) = o.most_chance.filter(|p| *p > 0.0) {
        t.add("CW PValue Threshold: ", &[&number(most)[..], b" "].concat());
    }
    t.add(
        "Area Threshold    ",
        &[&number(widen(o.smallest))[..], b" mm^2"].concat(),
    );
    if let Some(f) = &o.made {
        t.add("Synthesize        ", f);
    }
    if let Some(label) = &o.label {
        t.add("clabelfile ", label);
        t.flag("clabelinv  ", o.inverse);
    }
    if let Some(s) = &o.simulated {
        t.real("CSD thresh  ", b"%lf", s.threshold);
        t.count("CSD nreps    ", s.count());
        t.add("CSD simtype  ", &s.kind);
        t.add("CSD contrast ", &s.contrast);
        t.real("CSD confint  ", b"%lf", 90.0);
    }
    if o.fwhm > 0.0 {
        t.real("fwhm ", b"%lf", o.fwhm);
    }
    for (what, (v, at)) in [("max", found.most), ("min", found.least)] {
        let at = format!(" at vertex {at}");
        let v = number(widen(v));
        t.add(
            &format!("Overall {what} "),
            &[&v[..], at.as_bytes()].concat(),
        );
    }
    t.count("NClusters          ", clusters);
    t.flag("FixMNI = ", o.corrected);
    t.add("", b"");
    let _ = p;
}

/// The columns' names.
fn columns(t: &mut Lines, o: &Options) {
    let space = if o.corrected { "Tal" } else { "MNI" };
    let mut text = format!("ClusterNo  Max   VtxMax   Size(mm^2)  {space}X   {space}Y   {space}Z ");
    if o.simulated.is_some() {
        text += "   CWP    CWPLow    CWPHi";
    } else if o.fwhm > 0.0 {
        text += "  GRFCWP";
    }
    text += "   NVtxs    WghtVtx";
    if o.annotation.is_some() {
        text += "   Annot";
    }
    t.add(&text, b"");
}

fn row(t: &mut Vec<u8>, k: usize, c: &Cluster, o: &Options, libm: &Libm) {
    let mut most = widen(c.most);
    if o.as_chance {
        most = libm.pow(10.0, -most.abs());
        if o.chance_times > 1 {
            most = mul64(most, f64::from(o.chance_times));
        }
    }
    t.extend(format!("{:4}     ", k + 1).bytes());
    t.extend(sprintf_f64(b"%9.4f", most));
    t.extend(format!("  {:6}  ", c.at).bytes());
    t.extend(sprintf_f64(b"%8.2f", widen(c.area)));
    t.extend(b"  ");
    for x in if o.centroid { c.centre } else { c.place } {
        t.push(b' ');
        t.extend(sprintf_f64(b"%6.1f", widen(x)));
    }
    let chances: &[f64] = match (&o.simulated, o.fwhm > 0.0) {
        (Some(_), _) => &[c.p, c.p_low, c.p_high],
        (None, true) => &[c.p],
        (None, false) => &[],
    };
    for &p in chances {
        t.extend(b"  ");
        t.extend(sprintf_f64(b"%7.5lf", p));
    }
    t.extend(format!("  {:5}  ", c.vertices).bytes());
    t.extend(sprintf_f64(b"%10.2f", widen(c.weight)));
}
