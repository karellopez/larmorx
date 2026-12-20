// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The atlas's means renormalized by matching its label histograms to those of a library of
//! training subjects (track A's relay 73, for `mri_ca_register -histo-norm`): FreeSurfer 8.2.0's
//! `GCAmapRenormalizeWithHistograms` (`utils/gca.cpp` 14929-15144) with the label histograms'
//! file (`lhRead`, `lhAlloc`, `lhFindMostSimilarAcquisitionType`, `lhComputeMRIHistos`,
//! `lhComputeSimilarity`: 14721-14927).
//!
//! The library is `label_scales.dat` in the working folder, else
//! `$FREESURFER_HOME/average/label_scales.dat`: `nsubjects = <n>`, `ntypes = <t>`, `nlabels = <k>`
//! (each line read as `fgetl` reads, comments and blank lines skipped), the `k` labels on one
//! line, then for each subject `subject = <name> type = <type>`, its whole-head histogram (256
//! counts on one line), and for each label `label = <l>` and its histogram (made a probability
//! density). The image's acquisition type is the type whose subjects' whole-head histograms
//! correlate best on average with the image's histogram of its voxels of at least 1 (the first
//! subject is printed but left out of its type's average: FS-1355, kept). Each label's scale and
//! offset are the averages over that type's subjects of the linear fit (`HISTOfindLinearFit`,
//! scales 0.025 to 4, offset 0) of the atlas's label histogram (its first input's means) to the
//! subject's; every input frame's class means are then renormalized with them
//! (`GCAapplyRenormalization`), after the file `<base>.label_intensities.txt`.
//!
//! FS-1354 (class a): FreeSurfer gives the scale 1 and offset 0 to the first `k` label *values*
//! (`0` to `k - 1`) and sets those of the file's labels; every other label's scale and offset are
//! memory it never wrote, which it prints into `<base>.label_intensities.txt` and applies to the
//! atlas's classes of those labels (recon-all's atlas: labels 62, 72, 77, 80 and 85). Corrected
//! (rule A): scale 1, offset 0 (no renormalization), with a notice; `reproduce`: 0 and 0 (what an
//! untouched stack holds, as FreeSurfer's runs on the recorded inputs show for those labels; its
//! file's lines of labels no atlas has may hold other bytes).
//!
//! FS-1356 (class a): a library file that ends early or whose lines do not parse makes FreeSurfer
//! read through a null pointer or keep values it never read; here a clear error (rule B, both
//! modes).

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::{FS_1354, FS_1356};
use larmorx_freesurfer_core::diag::{DIAG_VERBOSE, DIAG_WRITE};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::histo::{
    Histogram, histo_correlate, histo_find_highest_peak_in_region, histo_find_linear_fit,
    histo_init, histo_make_pdf_in_place,
};
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, ERROR_NOFILE, Fatal};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::utils::{fgetl, file_exists, resolve};
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_volume::arith::{Pair, mri_binarize};
use larmorx_freesurfer_volume::cma::MAX_CMA_LABELS;
use larmorx_freesurfer_volume::mrihisto::mri_histogram_label;

use crate::gca::Gca;
use crate::gcam::cma_label_to_name;
use crate::histoscale::{gca_apply_renormalization, gca_check, gca_get_label_histogram};

/// `STRLEN`.
const STRLEN: usize = 1024;
/// `MAX_SUBJECTS`: the size of the subject counts by type.
const MAX_SUBJECTS: i32 = 10000;

/// C's `printf` of one number with `fmt`.
fn cf(fmt: &str, x: f64) -> String {
    larmorx_freesurfer_core::cstd::format_double(fmt, x).unwrap_or_default()
}

/// The label histograms' library (`LABEL_HISTOS`).
pub struct LabelHistos {
    pub nsubjects: i32,
    pub nlabels: i32,
    pub ntypes: i32,
    pub labels: Vec<i32>,
    pub types: Vec<i32>,
    pub subjects: Vec<String>,
    /// each subject's whole-head histogram (`subject_histos`)
    pub subject_histos: Vec<Histogram>,
    /// each subject's histogram of each label, made densities (`histos`)
    pub histos: Vec<Vec<Histogram>>,
}

/// C's `%d` of `sscanf` at the start of `s` (white space skipped, an optional sign, digits;
/// `None` when no digit follows); the rest after the number.
fn scan_int(s: &[u8]) -> Option<(i32, &[u8])> {
    let mut i = 0;
    while i < s.len() && larmorx_freesurfer_core::cstd::is_space(s[i]) {
        i += 1;
    }
    let start = i;
    if i < s.len() && (s[i] == b'-' || s[i] == b'+') {
        i += 1;
    }
    let digits = i;
    while i < s.len() && s[i].is_ascii_digit() {
        i += 1;
    }
    if i == digits {
        return None;
    }
    let v: i64 = std::str::from_utf8(&s[start..i]).ok()?.parse().ok()?;
    Some((v as i32, &s[i..]))
}

/// `sscanf`'s literal part of a format (`"nsubjects = "`): each white space of the format skips
/// any white space, each other byte must match. The rest, or `None`.
fn scan_literal<'a>(s: &'a [u8], lit: &str) -> Option<&'a [u8]> {
    let mut s = s;
    for &c in lit.as_bytes() {
        if larmorx_freesurfer_core::cstd::is_space(c) {
            while let Some((&b, r)) = s.split_first() {
                if !larmorx_freesurfer_core::cstd::is_space(b) {
                    break;
                }
                s = r;
            }
        } else {
            match s.split_first() {
                Some((&b, r)) if b == c => s = r,
                _ => return None,
            }
        }
    }
    Some(s)
}

/// `%s` of `sscanf`: white space skipped, the bytes up to the next white space.
fn scan_word(s: &[u8]) -> Option<(&[u8], &[u8])> {
    let mut i = 0;
    while i < s.len() && larmorx_freesurfer_core::cstd::is_space(s[i]) {
        i += 1;
    }
    let start = i;
    while i < s.len() && !larmorx_freesurfer_core::cstd::is_space(s[i]) {
        i += 1;
    }
    (i > start).then(|| (&s[start..i], &s[i..]))
}

/// FS-1356's end: the library does not parse.
fn malformed(g: &mut Globals, err: &mut dyn Write, fname: &str, what: &str) -> Fatal {
    g.notices.add(
        &FS_1356,
        format!("lhRead: {fname}: {what}: FreeSurfer reads through a null pointer or keeps values it never read; larmorx stops"),
    );
    let msg = format!("lhRead: {fname} does not parse ({what}) (larmorx)");
    match log::error_exit(g, err, ERROR_BADPARM, &msg) {
        Err(f) => f,
        Ok(()) => Fatal::Exit(ERROR_BADPARM),
    }
}

/// One histogram line's counts into `h` (bins `0..256` get `i` as their value): each `%d` read
/// in turn, the position moved past the next space (`strchr(cp, ' ') + 1`), stopping when no
/// space is left; a field that does not parse keeps the count before (the first one: FS-1356).
fn read_counts(line: &[u8], h: &mut Histogram) -> Result<(), &'static str> {
    let mut cp = line;
    let mut cnt: Option<i32> = None;
    for i in 0..256usize {
        if let Some((v, _)) = scan_int(cp) {
            cnt = Some(v);
        }
        let Some(c) = cnt else {
            return Err("a histogram line does not start with a count");
        };
        h.counts[i] = c as f32;
        h.bins[i] = i as f32;
        match cp.iter().position(|&b| b == b' ') {
            Some(p) => cp = &cp[p + 1..],
            None => break,
        }
    }
    Ok(())
}

fn new_histo(g: &mut Globals, err: &mut dyn Write) -> Result<Histogram, Fatal> {
    match histo_init(g, err, None, 256, 0.0, 255.0)? {
        Ret::New(h) => Ok(h),
        _ => unreachable!("HISTOinit without a histogram makes one"),
    }
}

/// `lhRead(fname)` (see the module); `ERROR_NOFILE` when it cannot be opened (`lhRead: could not
/// open file <fname>`).
pub fn lh_read(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    dir: Option<&Path>,
    fname: &str,
) -> Result<LabelHistos, Fatal> {
    let file = match std::fs::File::open(resolve(dir, fname)) {
        Ok(f) => f,
        Err(e) => {
            g.errno = log::errno_of(&e).unwrap_or(2);
            let _ = out.flush();
            log::error_exit(
                g,
                err,
                ERROR_NOFILE,
                &format!("lhRead: could not open file {fname}"),
            )?;
            return Err(Fatal::Exit(ERROR_NOFILE));
        }
    };
    let mut rd = std::io::BufReader::new(file);
    let mut header = |g: &mut Globals, err: &mut dyn Write, key: &str| -> Result<i32, Fatal> {
        let Some(line) = fgetl(&mut rd, STRLEN - 1) else {
            return Err(malformed(g, err, fname, "the file ends in its header"));
        };
        match scan_literal(&line, &format!("{key} = ")).and_then(scan_int) {
            Some((v, _)) => Ok(v),
            None => Err(malformed(g, err, fname, &format!("no `{key} = <n>` line"))),
        }
    };
    let nsubjects = header(g, err, "nsubjects")?;
    let ntypes = header(g, err, "ntypes")?;
    let nlabels = header(g, err, "nlabels")?;
    let _ = writeln!(
        out,
        "reading label histos for {nsubjects} subjects with {nlabels} labels each"
    );
    if nsubjects < 1 || nlabels < 0 || ntypes < 1 || nlabels > nsubjects.max(0) {
        // lhAlloc sizes the label list by the subject count
        return Err(malformed(g, err, fname, "counts out of range"));
    }
    let Some(line) = fgetl(&mut rd, STRLEN - 1) else {
        return Err(malformed(g, err, fname, "the file ends before its labels"));
    };
    let mut labels = Vec::with_capacity(nlabels as usize);
    let mut toks = line
        .split(|&b| b == b' ')
        .filter(|t| !t.is_empty())
        .map(|t| t.to_vec());
    for _ in 0..nlabels {
        match toks.next().as_deref().and_then(scan_int) {
            Some((v, _)) => labels.push(v),
            None => return Err(malformed(g, err, fname, "fewer labels than nlabels")),
        }
    }
    let (ns, nl) = (nsubjects as usize, nlabels as usize);
    let (mut types, mut subjects) = (vec![0i32; ns], vec![String::new(); ns]);
    let mut subject_histos = Vec::with_capacity(ns);
    let mut histos = Vec::with_capacity(ns);
    for s in 0..ns {
        let Some(line) = fgetl(&mut rd, STRLEN - 1) else {
            return Err(malformed(g, err, fname, "the file ends before a subject"));
        };
        let parsed = scan_literal(&line, "subject = ")
            .and_then(scan_word)
            .and_then(|(w, r)| scan_literal(r, " type = ").map(|r| (w, r)))
            .and_then(|(w, r)| scan_int(r).map(|(t, _)| (w, t)));
        let Some((w, t)) = parsed else {
            return Err(malformed(g, err, fname, "a subject line does not parse"));
        };
        if w.len() > 99 || t < 0 || t >= ntypes.min(MAX_SUBJECTS) {
            return Err(malformed(
                g,
                err,
                fname,
                "a subject's name or type out of range",
            ));
        }
        subjects[s] = String::from_utf8_lossy(w).into_owned();
        types[s] = t;
        let mut sh = new_histo(g, err)?;
        let Some(line) = fgetl(&mut rd, 2 * STRLEN - 1) else {
            return Err(malformed(g, err, fname, "the file ends before a histogram"));
        };
        if let Err(w) = read_counts(&line, &mut sh) {
            return Err(malformed(g, err, fname, w));
        }
        subject_histos.push(sh);
        let mut hs = Vec::with_capacity(nl);
        for _ in 0..nl {
            let Some(line) = fgetl(&mut rd, STRLEN - 1) else {
                return Err(malformed(g, err, fname, "the file ends before a label"));
            };
            if scan_literal(&line, "label = ").and_then(scan_int).is_none() {
                return Err(malformed(
                    g,
                    err,
                    fname,
                    "a `label = <l>` line does not parse",
                ));
            }
            let mut h = new_histo(g, err)?;
            let Some(line) = fgetl(&mut rd, 2 * STRLEN - 1) else {
                return Err(malformed(g, err, fname, "the file ends before a histogram"));
            };
            if let Err(w) = read_counts(&line, &mut h) {
                return Err(malformed(g, err, fname, w));
            }
            histo_make_pdf_in_place(&mut h);
            hs.push(h);
        }
        histos.push(hs);
    }
    Ok(LabelHistos {
        nsubjects,
        nlabels,
        ntypes,
        labels,
        types,
        subjects,
        subject_histos,
        histos,
    })
}

/// `lhFindMostSimilarAcquisitionType(lh, mri)`: the image's histogram of its voxels of at least 1
/// (`MRIhistogramLabel` of `MRIbinarize(mri, 1, 0, 1)`'s label 1, 256 bins) correlated with each
/// subject's whole-head histogram (printed), averaged by type over the subjects but the first
/// (FS-1355), the type of the largest average above 0 (0 when none).
pub fn lh_find_most_similar_acquisition_type(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    lh: &LabelHistos,
    mri: &Mri,
) -> Result<i32, Fatal> {
    let label = match mri_binarize(g, out, err, Pair::New(mri), 1.0, 0.0, 1.0)? {
        Ret::New(m) => m,
        _ => unreachable!("MRIbinarize without a destination makes one"),
    };
    let mh = mri_histogram_label(g, err, mri, &label, 1, 256)?;
    let nt = lh.ntypes as usize;
    let (mut avg, mut count) = (vec![0.0f64; nt], vec![0i32; nt]);
    let sim0 = histo_correlate(g, err, &mh, &lh.subject_histos[0])?;
    let _ = writeln!(
        out,
        "subject {} (0): sim = {}",
        lh.subjects[0],
        cf("%f", sim0)
    );
    for s in 1..lh.nsubjects as usize {
        let sim = histo_correlate(g, err, &mh, &lh.subject_histos[s])?;
        let _ = writeln!(
            out,
            "type {}, subject {}, ({s}): sim = {}",
            lh.types[s],
            lh.subjects[s],
            cf("%f", sim)
        );
        let t = lh.types[s] as usize;
        avg[t] = sse::add64(avg[t], sim);
        count[t] += 1;
    }
    // FS-1355 (rule C, kept in both modes): the first subject is not in its type's average
    let (mut max_ind, mut max_sim) = (0i32, 0.0f64);
    for n in 0..nt {
        avg[n] = sse::div64(avg[n], f64::from(count[n]));
        let _ = writeln!(
            out,
            "type {n} ({} subjects): avg corr = {}",
            count[n],
            cf("%2.3f", avg[n])
        );
        if avg[n] > max_sim {
            max_sim = avg[n];
            max_ind = n as i32;
        }
    }
    let _ = writeln!(out, "best matching acquisition = {max_ind}");
    Ok(max_ind)
}

/// `GCAmapRenormalizeWithHistograms(gca, mri, transform, logfp, base_name, ...)` (see the module):
/// `logfp` is `mri_ca_register`'s log, open only with `DIAG_WRITE` (not ported here).
#[allow(clippy::too_many_arguments)]
pub fn gca_map_renormalize_with_histograms(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    gca: &mut Gca,
    mri: &Mri,
    base_name: Option<&str>,
) -> Result<(), Fatal> {
    if g.gdiag & (DIAG_WRITE | DIAG_VERBOSE) != 0 {
        log::error_exit(
            g,
            err,
            ERROR_BADPARM,
            "GCAmapRenormalizeWithHistograms: its diagnostic log and norm_offset.plt are not ported yet (larmorx)",
        )?;
    }
    let fname = if file_exists(dir, "label_scales.dat") {
        "label_scales.dat".to_string()
    } else {
        // getenv: a missing FREESURFER_HOME prints as glibc's "(null)"
        let home = env
            .get("FREESURFER_HOME")
            .map(|h| h.to_string_lossy().into_owned())
            .unwrap_or_else(|| "(null)".to_string());
        format!("{home}/average/label_scales.dat")
    };
    let lh = lh_read(g, out, err, dir, &fname)?;
    let acq_type = lh_find_most_similar_acquisition_type(g, out, err, &lh, mri)?;
    let n = MAX_CMA_LABELS as usize;
    // `None`: never written (FS-1354)
    let mut label_scales: Vec<Option<f32>> = vec![None; n];
    let mut label_offsets: Vec<Option<f32>> = vec![None; n];
    let mut label_peaks = vec![0.0f32; n];
    let _ = writeln!(out, "renormalizing by  histogram matching....");
    for frame in 0..mri.nframes.max(0) {
        for l in 0..(lh.nlabels.max(0) as usize).min(n) {
            label_scales[l] = Some(1.0);
            label_offsets[l] = Some(0.0);
        }
        let _ = writeln!(out, "renormalizing input #{frame}");
        for j in 0..lh.nlabels as usize {
            let l = lh.labels[j];
            if !(0..MAX_CMA_LABELS).contains(&l) {
                return Err(malformed(g, err, &fname, "a label out of range"));
            }
            let lu = l as usize;
            let mut h_gca = gca_get_label_histogram(g, err, gca, l, 0)?;
            histo_make_pdf_in_place(&mut h_gca);
            let (mut avg_scale, mut avg_offset, mut num) = (0.0f32, 0.0f32, 0i32);
            for s in 0..lh.nsubjects as usize {
                if lh.types[s] != acq_type {
                    continue;
                }
                num += 1;
                let (_, scale, offset) =
                    histo_find_linear_fit(g, &h_gca, &lh.histos[s][j], 0.025, 4.0, 0.0, 0.0);
                avg_scale = sse::add(avg_scale, scale);
                avg_offset = sse::add(avg_offset, offset);
            }
            avg_scale = sse::div(avg_scale, num as f32);
            avg_offset = sse::div(avg_offset, num as f32);
            label_offsets[lu] = Some(avg_offset);
            label_scales[lu] = Some(avg_scale);
            let gca_peak = histo_find_highest_peak_in_region(&h_gca, 0, h_gca.nbins);
            if gca_peak < 0 {
                continue;
            }
            let p = gca_peak as usize;
            let _ = writeln!(
                out,
                "{}: gca peak = {} ({}), scaling to {}",
                cma_label_to_name(l),
                cf("%2.5f", f64::from(h_gca.counts[p])),
                cf("%2.0f", f64::from(h_gca.bins[p])),
                cf(
                    "%2.1f",
                    f64::from(sse::add(sse::mul(h_gca.bins[p], avg_scale), avg_offset))
                )
            );
            label_peaks[lu] = h_gca.bins[p];
            let _ = out.flush();
        }
    }
    // FS-1354: the labels FreeSurfer never gave a scale or an offset
    let fill = if g.notices.reproduce() {
        (0.0, 0.0)
    } else {
        (1.0, 0.0)
    };
    let mut unset_in_atlas = Vec::new();
    let present = atlas_labels(gca);
    let scales: Vec<f32> = (0..n)
        .map(|l| {
            label_scales[l].unwrap_or_else(|| {
                if present[l] {
                    unset_in_atlas.push(l);
                }
                fill.0
            })
        })
        .collect();
    let offsets: Vec<f32> = (0..n).map(|l| label_offsets[l].unwrap_or(fill.1)).collect();
    if !unset_in_atlas.is_empty() || label_scales.iter().any(|s| s.is_none()) {
        g.notices.add(
            &FS_1354,
            format!(
                "GCAmapRenormalizeWithHistograms: labels without a histogram in the library (of the atlas's: {unset_in_atlas:?}) get a scale and an offset FreeSurfer never wrote (memory contents); larmorx gives them {} and {}",
                fill.0, fill.1
            ),
        );
    }
    if let Some(base) = base_name {
        let fname = format!("{base}.label_intensities.txt");
        let _ = writeln!(out, "saving intensity scales to {fname}");
        let file = match std::fs::File::create(resolve(dir, &fname)) {
            Ok(f) => f,
            Err(e) => {
                g.errno = log::errno_of(&e).unwrap_or(2);
                let p = g.progname.clone();
                let _ = out.flush();
                log::error_exit(
                    g,
                    err,
                    ERROR_NOFILE,
                    &format!("{p}: could not open intensity tracking file {fname}"),
                )?;
                return Err(Fatal::Exit(ERROR_NOFILE));
            }
        };
        let mut fp = std::io::BufWriter::new(file);
        for l in 0..n {
            let _ = writeln!(
                fp,
                "{l} {} {} {} {}",
                cma_label_to_name(l as i32),
                cf("%2.2f", f64::from(scales[l])),
                cf("%2.1f", f64::from(offsets[l])),
                cf("%2.0f", f64::from(label_peaks[l]))
            );
        }
        let _ = fp.flush();
        drop(fp);
        if env.get("EXIT_AFTER_INT").is_some() {
            let _ = out.flush();
            return Err(Fatal::Exit(0));
        }
    }
    gca_check(g, err, gca);
    for frame in 0..mri.nframes.max(0) {
        gca_apply_renormalization(g, out, err, gca, &scales, &offsets, frame as usize, -1);
    }
    gca_check(g, err, gca);
    Ok(())
}

/// The labels some node of the atlas has a class of.
fn atlas_labels(gca: &Gca) -> Vec<bool> {
    let mut seen = vec![false; (MAX_CMA_LABELS as usize).max(65536)];
    for node in &gca.nodes {
        let nl = (node.nlabels.max(0) as usize).min(node.labels.len());
        for &l in &node.labels[..nl] {
            seen[usize::from(l)] = true;
        }
    }
    seen
}
