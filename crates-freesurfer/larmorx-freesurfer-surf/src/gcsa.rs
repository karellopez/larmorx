// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The Gaussian classifier surface array (`utils/gcsa.cpp` and `include/gcsa.h`; relay 3 of track G,
//! for `mris_ca_label`, queue item 3.5-17): the atlas read (`GCSAread` 777, `GCSAalloc` 62,
//! `gcsaFixSingularCovarianceMatrices` 2154), its covariances set to the identity
//! (`GCSAsetCovariancesToIdentity` 2135), a surface's inputs (`GCSA::load_default_data` 2540,
//! `GCSAload_inputs` 1601), the most likely labels (`GCSAbuildMostLikelyLabels` 915), the
//! classification (`GCSAlabel` 951, `GCSANclassify` 1002), the Markov field's relabelling
//! (`GCSAreclassifyUsingGibbsPriors` 1299, `MRIScomputeVertexPermutation` 1401,
//! `gcsaNbhdGibbsLogLikelihood` 1418, `gcsaVertexGibbsLogLikelihood` 1441, `edge_to_index` 1264),
//! the midline from an aseg (`GCSArelabelWithAseg` 2247), the marked vertices' classification
//! (`GCSAreclassifyMarked` 2302), the small islands (`GCSArelabelIslands` 2478,
//! `GCSAreclassifyLabel` 1555) with `utils/mrisurf_defect.cpp`'s `MRISsegmentAnnotated` (15143)
//! and `utils/label.cpp`'s `LabelFillAnnotated`.
//!
//! The same numbers in FreeSurfer's order, with what it computes again at every use kept: the prior
//! node nearest to each vertex and the classifier node nearest to each prior node (two surface
//! searches at every likelihood in FreeSurfer; the sphere does not change), each class's inverse
//! covariance, determinant and logarithms, the edges' directions; an annotation lives in one array
//! during the Markov field's passes. The searches run on the run's threads (FreeSurfer's are not
//! threaded; the answers are the same for any count).
//!
//! The atlas's class priors are held in shared arrays ([`Cp`]) instead of a block of memory per
//! list (eight for every label of each of the 163,842 nodes in FreeSurfer).
//!
//! Defects (`larmorx_core::defects`; the mechanisms in `docs/findings/freesurfer-mris-ca-label.md`):
//! FS-1681 (the most likely labels of a surface: a failed assertion always), FS-1682 (an atlas
//! that ends early), FS-1683 (an atlas's sizes past FreeSurfer's tables), FS-1684 (the test for a
//! singular covariance reads another class's matrix), FS-1685 (the islands' likelihoods cut to
//! whole numbers), FS-1686 (an atlas without its colour table), FS-1687 (averages asked for the
//! second or third input: labelled without them), FS-1688 (a vertex too far from the atlas's sphere), FS-1697
//! (a told vertex one of whose labels has no class).

// The loops index as FreeSurfer's C does (one vertex number for several arrays).
#![allow(clippy::needless_range_loop)]

use std::io::{BufRead, Read, Write};
use std::path::Path;

use larmorx_core::defects::{
    FS_1681, FS_1682, FS_1683, FS_1684, FS_1685, FS_1686, FS_1687, FS_1688, FS_1697,
};
use larmorx_core::math;
use larmorx_freesurfer_core::cscan::{ERANGE, Stream};
use larmorx_freesurfer_core::cstd::{double_to_int_x86, fmt_f, format_double};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{
    self, ERROR_BADFILE, ERROR_BADPARM, ERROR_NOFILE, ERROR_NOMEMORY, Fatal, NO_ERROR,
};
use larmorx_freesurfer_core::matrix::{MATRIX_REAL, Matrix, dot_float};
use larmorx_freesurfer_core::matrix_io::matrix_ascii_read_from;
use larmorx_freesurfer_core::matrix_ops::{
    fzero, matrix_determinant, matrix_identity, matrix_inverse, matrix_print,
};
use larmorx_freesurfer_core::random::random_number;
use larmorx_freesurfer_core::sse::{add, add64, div64, mul64, sub64};
use larmorx_freesurfer_core::utils::{nint, stricmp};
use larmorx_freesurfer_io::annotation::{annotation_to_index, annotation_to_name};
use larmorx_freesurfer_io::cfile::CFile;
use larmorx_freesurfer_io::colortab::{
    ctab_annotation_at_index, ctab_find_annotation, ctab_find_name,
};
use larmorx_freesurfer_io::colortab_bin::ctab_read_from_binary;
use larmorx_freesurfer_io::fio::{Slot49, fread_float, fread_int_in, fread_int_raw};
use larmorx_freesurfer_mri::ctab::ColorTable;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, Mri, mri_alloc_sequence};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::cma::{is_caudate, is_cc, is_lat_vent, is_thalamus};

use crate::aaa::SurfGlobals;
use crate::coords::Io;
use crate::discrete::clear_marks;
use crate::mht::Mht;
use crate::mris::Mris;
use crate::views::CURRENT_VERTICES;
use crate::{
    annot, curvfile, ico, metric, par, project, props, props5, props10, props11, surfmri, valcopy,
};

/// `GCSA_MAGIC`.
const GCSA_MAGIC: i32 = 0xabab_cdcd_u32 as i32;
/// `TAG_OLD_COLORTABLE`.
const TAG_OLD_COLORTABLE: i32 = 1;
/// `GCSA_NORMALIZE`: an input's flag.
const GCSA_NORMALIZE: i32 = 1;
/// `GCSA_MAX_INPUTS`: the inputs' places.
const GCSA_MAX_INPUTS: i32 = 10;
/// `STRLEN`: an input's name.
const STRLEN: i32 = 1024;
/// `GIBBS_SURFACE_NEIGHBORS`: the edges' directions a class's neighbour priors tell apart.
const DIRECTIONS: usize = 4;
/// `BIG_AND_NEGATIVE`: the logarithm given to what never occurred in the training.
const BIG_AND_NEGATIVE: f64 = -10_000_000.0;
/// `MIN_DET` (`gcsaFixSingularCovarianceMatrices`).
const MIN_DET: f64 = 1e-7;
/// `EDOM`.
const EDOM: i32 = 33;
/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;

fn nverts(mris: &Mris) -> usize {
    usize::try_from(mris.nvertices).unwrap_or(0)
}

/// The C library's own `log(x)` (`original`: [`Globals::original_rounding`]), else the correctly
/// rounded one.
fn ln(original: bool, x: f64) -> f64 {
    if original {
        math::log_glibc(x)
    } else {
        math::log(x)
    }
}

/// The `errno` the C library's `log(x)` sets, which FreeSurfer's next error message prints (0: none).
fn ln_errno(x: f64) -> i32 {
    if x == 0.0 {
        ERANGE
    } else if x < 0.0 {
        EDOM
    } else {
        0
    }
}

/// `GCSA_INPUT`: one input of the atlas.
#[derive(Clone, Debug, Default)]
pub struct GcsaInput {
    pub itype: i32,
    /// The input's name (a C string's bytes).
    pub fname: Vec<u8>,
    pub navgs: i32,
    pub flags: i32,
}

/// `GCS`: the likelihood of one label at one classifier node.
#[derive(Clone, Debug)]
pub struct Gcs {
    pub v_means: Matrix,
    pub m_cov: Matrix,
    pub total_training: i32,
    pub regularized: bool,
}

/// `GCSA_NODE`: the labels of a classifier node and their likelihoods.
#[derive(Clone, Debug, Default)]
pub struct GcsaNode {
    pub labels: Vec<i32>,
    pub gcs: Vec<Gcs>,
}

impl GcsaNode {
    /// `GCSAgetGC(gcsan, label, &n)`: the place of the first likelihood of `label`.
    pub fn find(&self, label: i32) -> Option<usize> {
        self.labels.iter().position(|&l| l == label)
    }
}

/// `CP`: the prior of one label at one prior node; its neighbours' labels and priors by the edge's
/// direction are `nbr_labels` and `nbr_priors` of the atlas from `start` on, direction after direction.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cp {
    pub prior: f32,
    pub start: usize,
    pub nlabels: [u16; DIRECTIONS],
}

impl Cp {
    /// The places of direction `i`'s labels.
    fn range(&self, i: usize) -> std::ops::Range<usize> {
        let from = self.start
            + self.nlabels[..i]
                .iter()
                .map(|&n| usize::from(n))
                .sum::<usize>();
        from..from + usize::from(self.nlabels[i])
    }
}

/// `GCSA`: the atlas.
pub struct Gcsa {
    pub ninputs: i32,
    pub icno_priors: i32,
    pub icno_classifiers: i32,
    pub mris_priors: Mris,
    pub mris_classifiers: Mris,
    pub mht_priors: Mht,
    pub mht_classifiers: Mht,
    pub gc_nodes: Vec<GcsaNode>,
    /// `cp_nodes`: node `k`'s labels and priors are places `cp_first[k]..cp_first[k + 1]` of
    /// `cp_labels` and `cps`.
    pub cp_first: Vec<usize>,
    pub cp_labels: Vec<i32>,
    pub cps: Vec<Cp>,
    pub nbr_labels: Vec<i32>,
    pub nbr_priors: Vec<f32>,
    pub inputs: Vec<GcsaInput>,
    pub ct: Option<ColorTable>,
    /// `inputvals`: the surface's inputs, one frame each.
    pub inputvals: Option<Mri>,
}

/// What a likelihood reads of one class, computed once.
struct Class {
    means: Vec<f32>,
    /// `MatrixInverse(m_cov)`'s rows (`None`: it has none).
    inv: Option<Vec<f32>>,
    /// `MatrixDeterminant(m_cov)`.
    det: f64,
    /// `-0.5 * log(det)`'s second term, `0.5 * log(det)`.
    half_log_det: f64,
}

/// What every step reads again and again: the nodes of each vertex and the classes' numbers.
pub struct Nodes {
    /// The prior node nearest to each vertex (-1: none in reach).
    prior: Vec<i32>,
    /// The classifier node nearest to each prior node some vertex uses (-1: none; -2: not used).
    classifier: Vec<i32>,
    /// Each classifier node's classes, in the node's order.
    classes: Vec<Vec<Class>>,
    /// Each prior's place in its vertex's classifier node, for the nodes in use (`u32::MAX`: none).
    gc_of_cp: Vec<u32>,
    /// `log` of each class prior and of each neighbour prior, for the nodes in use
    /// (`BIG_AND_NEGATIVE` for a neighbour prior within `FLT_EPSILON` of 0).
    log_prior: Vec<f64>,
    log_nbr: Vec<f64>,
}

/// The crash of an atlas FreeSurfer cannot use (`reproduce`).
fn crash() -> Fatal {
    Fatal::Exit(SEGFAULT)
}

/// `GCSAalloc`'s surface of order `order`: `$FREESURFER_HOME/lib/bem/ic<order>.tri` on the sphere of
/// radius 100, and its vertices' hash table of twice the longest edge.
#[allow(clippy::too_many_arguments)]
fn sphere(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    home: &str,
    order: i32,
    (ninputs, a, b): (i32, i32, i32),
) -> Result<Option<Mris>, Fatal> {
    let fname = format!("{home}/lib/bem/ic{order}.tri");
    let Some(mut s) = ico::ico_read(g, sg, io, dir, &fname)? else {
        log::error_exit(
            g,
            io.err,
            ERROR_NOMEMORY,
            &format!("GCSAalloc({ninputs}, {a}, {b}): could not read ico {fname}"),
        )?;
        return Ok(None);
    };
    project::project_onto_sphere(g, io, &mut s, 100.0);
    Ok(Some(s))
}

/// The hash table of an atlas sphere's vertices (`MHTcreateVertexTable_Resolution` at twice the
/// longest edge of `MRIScomputeVertexSpacingStats`).
fn table(g: &mut Globals, sg: &mut SurfGlobals, io: &mut Io, s: &mut Mris) -> Result<Mht, Fatal> {
    let stats = props::compute_vertex_spacing_stats(g, sg, io, s, CURRENT_VERTICES)?;
    Mht::create_vertex_table_resolution(g, io.err, s, CURRENT_VERTICES, (2.0 * stats.max) as f32)
}

/// The atlas's file being read: the stream, `freadInt`'s memory and whether the file has ended early.
struct Reader {
    fp: CFile,
    slot: Slot49,
}

impl Reader {
    fn int(&mut self, g: &mut Globals) -> i32 {
        fread_int_in(g, &mut self.fp, &mut self.slot)
    }

    fn float(&mut self, g: &mut Globals, io: &mut Io) -> f32 {
        fread_float(g, io.err, &mut self.fp)
    }
}

/// The stream as the matrix reader takes it, one byte seen ahead.
struct Ahead<'a>(&'a mut CFile, [u8; 1]);

impl Read for Ahead<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        Ok(self.0.read_bytes(buf))
    }
}

impl BufRead for Ahead<'_> {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        match self.0.peek() {
            Some(b) => {
                self.1 = [b];
                Ok(&self.1)
            }
            None => Ok(&[]),
        }
    }

    fn consume(&mut self, n: usize) {
        for _ in 0..n {
            self.0.getc();
        }
    }
}

/// The end of a file that stops before its last number (FS-1682): `GCSAread(<f>): the file ends early`
/// and no atlas. FreeSurfer reads on from memory: a file cut in its classes crashes it (`reproduce`:
/// that end); one cut in its priors keeps it busy without end, one cut in its header gives a surface
/// of no labels (`reproduce` ends these as the first).
fn ends_early(g: &mut Globals, io: &mut Io, fname: &str, what: &str) -> Result<(), Fatal> {
    g.notices.add(
        &FS_1682,
        format!(
            "GCSAread: {fname} ends early, in {what}: FreeSurfer reads on from memory: it crashes, never ends or labels the surface with nothing"
        ),
    );
    if g.notices.reproduce() {
        return Err(crash());
    }
    log::error_printf(
        g,
        io.err,
        ERROR_BADFILE,
        &format!("GCSAread({fname}): the file ends early (in {what})"),
    );
    Ok(())
}

/// A size of the file outside FreeSurfer's tables (FS-1683).
fn bad_size(g: &mut Globals, io: &mut Io, fname: &str, what: &str) -> Result<(), Fatal> {
    g.notices.add(
        &FS_1683,
        format!("GCSAread: {fname}: {what}: FreeSurfer writes outside its tables"),
    );
    if g.notices.reproduce() {
        return Err(crash());
    }
    log::error_printf(
        g,
        io.err,
        ERROR_BADFILE,
        &format!("GCSAread({fname}): {what}"),
    );
    Ok(())
}

/// `calloc(n, size)` of a count the file gives: a negative one fails (`ErrorExit`).
fn count(g: &mut Globals, io: &mut Io, n: i32, message: &str) -> Result<usize, Fatal> {
    match usize::try_from(n) {
        Ok(n) => Ok(n),
        Err(_) => {
            // the C library's `errno` for the failed allocation
            g.errno = 12;
            log::error_exit(g, io.err, ERROR_NOMEMORY, message)?;
            Err(Fatal::Exit(1))
        }
    }
}

/// `GCSAread(fname)`: the atlas (big-endian numbers): the magic number, the inputs' count, the orders of
/// the classifiers' and the priors' icosahedra, each input (type, name, averages, flags); per
/// classifier node its labels' count and training count and per label the annotation, the training
/// count, the means and the covariance (`MatrixAsciiReadFrom`); per prior node its labels' count
/// and training count and per label the annotation, the prior and for each of four directions the
/// neighbours' count, the labels' count (a `short`), the labels and their priors; then the tags until
/// the end: 1, a colour table (`reading color table from GCSA file....` on standard output; kept when
/// it has entries and a name). The covariances are then made invertible
/// ([`fix_singular_covariances`]).
///
/// `None` after `GCSAread(<f>): could not open file` (`ERROR_NOFILE`) or `GCSAread(<f>): file magic #<x>
/// != GCSA_MAGIC (<y>)` (`ERROR_BADFILE`). `FREESURFER_HOME` must be set (`<program>: FREESURFER_HOME
/// not defined in environment`), the icosahedra readable. FS-1682, FS-1683, FS-1686.
pub fn gcsa_read(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    fname: &str,
) -> Result<Option<Gcsa>, Fatal> {
    let fp = match CFile::open(dir, fname, "rb") {
        Ok(f) => f,
        Err(e) => {
            g.errno = e;
            log::error_printf(
                g,
                io.err,
                ERROR_NOFILE,
                &format!("GCSAread({fname}): could not open file"),
            );
            return Ok(None);
        }
    };
    let mut r = Reader {
        fp,
        slot: Slot49::new(),
    };
    let magic = r.int(g);
    if magic != GCSA_MAGIC {
        log::error_printf(
            g,
            io.err,
            ERROR_BADFILE,
            &format!("GCSAread({fname}): file magic #{magic:x} != GCSA_MAGIC ({GCSA_MAGIC:x})"),
        );
        return Ok(None);
    }
    let ninputs = r.int(g);
    let icno_classifiers = r.int(g);
    let icno_priors = r.int(g);
    if r.fp.feof() {
        ends_early(g, io, fname, "its header")?;
        return Ok(None);
    }
    if !(1..=GCSA_MAX_INPUTS).contains(&ninputs) {
        bad_size(g, io, fname, &format!("{ninputs} inputs, not 1 to 10"))?;
        return Ok(None);
    }
    // GCSAalloc(ninputs, icno_priors, icno_classifiers)
    let Some(home) = io
        .env
        .get("FREESURFER_HOME")
        .map(|h| h.to_string_lossy().into_owned())
    else {
        let m = format!("{}: FREESURFER_HOME not defined in environment", g.progname);
        log::error_exit(g, io.err, ERROR_BADPARM, &m)?;
        return Ok(None);
    };
    let Some(mut mris_classifiers) = sphere(
        g,
        sg,
        io,
        dir,
        &home,
        icno_classifiers,
        (ninputs, icno_classifiers, icno_priors),
    )?
    else {
        return Ok(None);
    };
    let Some(mut mris_priors) = sphere(
        g,
        sg,
        io,
        dir,
        &home,
        icno_priors,
        (ninputs, icno_priors, icno_classifiers),
    )?
    else {
        return Ok(None);
    };
    let mht_classifiers = table(g, sg, io, &mut mris_classifiers)?;
    let mht_priors = table(g, sg, io, &mut mris_priors)?;

    let mut inputs = Vec::new();
    for _ in 0..ninputs {
        let itype = r.int(g);
        let j = r.int(g);
        if !(0..=STRLEN).contains(&j) && !r.fp.feof() {
            bad_size(g, io, fname, &format!("an input's name of {j} bytes"))?;
            return Ok(None);
        }
        let mut name = vec![0u8; usize::try_from(j).unwrap_or(0).min(STRLEN as usize)];
        r.fp.read_bytes(&mut name);
        name.truncate(name.iter().position(|&c| c == 0).unwrap_or(name.len()));
        let navgs = r.int(g);
        let flags = r.int(g);
        inputs.push(GcsaInput {
            itype,
            fname: name,
            navgs,
            flags,
        });
    }
    if r.fp.feof() {
        ends_early(g, io, fname, "its inputs")?;
        return Ok(None);
    }

    // the class statistics
    let mut gc_nodes = Vec::with_capacity(nverts(&mris_classifiers));
    for vno in 0..nverts(&mris_classifiers) {
        let n = r.int(g);
        if r.fp.feof() {
            ends_early(g, io, fname, &format!("classifier node {vno}"))?;
            return Ok(None);
        }
        let n = count(
            g,
            io,
            n,
            &format!("GCSAread({fname}): could not allocate gcs {vno}"),
        )?;
        r.int(g); // total_training
        if r.fp.feof() {
            ends_early(g, io, fname, &format!("classifier node {vno}"))?;
            return Ok(None);
        }
        let mut node = GcsaNode::default();
        for _ in 0..n {
            node.labels.push(r.int(g));
            let total_training = r.int(g);
            let mut read = |g: &mut Globals, io: &mut Io| {
                matrix_ascii_read_from(g, io.out, io.err, &mut Ahead(&mut r.fp, [0]), None)
                    .map(|m| m.into_new())
            };
            let v_means = read(g, io)?;
            let m_cov = read(g, io)?;
            let (Some(v_means), Some(m_cov)) = (v_means, m_cov) else {
                // (the error message just printed flushed standard output)
                let _ = io.out.flush();
                ends_early(g, io, fname, &format!("classifier node {vno}"))?;
                return Ok(None);
            };
            let real = |m: &Matrix, rows: i32, cols: i32| {
                m.mtype == MATRIX_REAL && m.rows == rows && m.cols == cols
            };
            if !real(&v_means, ninputs, 1) || !real(&m_cov, ninputs, ninputs) {
                bad_size(
                    g,
                    io,
                    fname,
                    &format!(
                        "classifier node {vno} has means of {} x {} and a covariance of {} x {} for {ninputs} inputs",
                        v_means.rows, v_means.cols, m_cov.rows, m_cov.cols
                    ),
                )?;
                return Ok(None);
            }
            node.gcs.push(Gcs {
                v_means,
                m_cov,
                total_training,
                regularized: false,
            });
        }
        gc_nodes.push(node);
    }

    // the priors
    let np = nverts(&mris_priors);
    let mut cp_first = Vec::with_capacity(np + 1);
    let (mut cp_labels, mut cps) = (Vec::with_capacity(2 * np), Vec::with_capacity(2 * np));
    let (mut nbr_labels, mut nbr_priors) = (Vec::with_capacity(8 * np), Vec::with_capacity(8 * np));
    cp_first.push(0);
    for vno in 0..np {
        let n = r.int(g);
        if r.fp.feof() {
            ends_early(g, io, fname, &format!("prior node {vno}"))?;
            return Ok(None);
        }
        let n = count(
            g,
            io,
            n,
            &format!("GCSAread({fname}): could not allocate cps {vno}"),
        )?;
        r.int(g); // total_training
        for _ in 0..n {
            if r.fp.feof() {
                break;
            }
            cp_labels.push(r.int(g));
            let mut cp = Cp {
                prior: r.float(g, io),
                start: nbr_labels.len(),
                nlabels: [0; DIRECTIONS],
            };
            for i in 0..DIRECTIONS {
                r.int(g); // total_nbrs
                // (a `short` in FreeSurfer)
                let k = r.int(g) as i16;
                if r.fp.feof() {
                    ends_early(g, io, fname, &format!("prior node {vno}"))?;
                    return Ok(None);
                }
                let k = count(
                    g,
                    io,
                    i32::from(k),
                    &format!(
                        "GCSAread: couldn't allocate labels to cpn->nlabels[{i}]:{} of {n} labels",
                        i32::from(k) + 1
                    ),
                )?;
                cp.nlabels[i] = k as u16;
                for _ in 0..k {
                    nbr_labels.push(r.int(g));
                    nbr_priors.push(r.float(g, io));
                }
            }
            cps.push(cp);
        }
        if r.fp.feof() {
            ends_early(g, io, fname, &format!("prior node {vno}"))?;
            return Ok(None);
        }
        cp_first.push(cps.len());
    }

    // the tags
    let mut ct = None;
    while !r.fp.feof() {
        let (tag, got) = fread_int_raw(&mut r.fp, &mut r.slot);
        // (FreeSurfer's number after the end of the file is memory contents, not the tag's)
        if got == 4 && i32::from_be_bytes(tag) == TAG_OLD_COLORTABLE {
            let _ = writeln!(io.out, "reading color table from GCSA file....");
            match ctab_read_from_binary(g, io.out, io.err, Some(&mut r.fp)) {
                Some(t) => {
                    if t.nentries() > 0 && !t.fname.is_empty() {
                        ct = Some(t);
                    }
                }
                None => {
                    // `tmp_ct->nentries` of the NULL the reader gave
                    g.notices.add(
                        &FS_1686,
                        format!("GCSAread: {fname}: its colour table cannot be read (FreeSurfer crashes)"),
                    );
                    if g.notices.reproduce() {
                        // (the reader's error message flushed standard output)
                        let _ = io.out.flush();
                        return Err(crash());
                    }
                    log::error_printf(
                        g,
                        io.err,
                        ERROR_BADFILE,
                        &format!("GCSAread({fname}): could not read its color table"),
                    );
                    return Ok(None);
                }
            }
        }
    }
    let mut gcsa = Gcsa {
        ninputs,
        icno_priors,
        icno_classifiers,
        mris_priors,
        mris_classifiers,
        mht_priors,
        mht_classifiers,
        gc_nodes,
        cp_first,
        cp_labels,
        cps,
        nbr_labels,
        nbr_priors,
        inputs,
        ct,
        inputvals: None,
    };
    fix_singular_covariances(g, sg, io, dir, &mut gcsa)?;
    Ok(Some(gcsa))
}

/// `gcsaFixSingularCovarianceMatrices(gcsa)`: the mean variance of each input over the classes with
/// enough training (their count times the inputs above 2.5 times the parameters', or no
/// training and a determinant above 1): `average std = <sd> ...  using min determinant for
/// regularization = <d>` on standard output, `<d>` their product over 100 for each input (without
/// such a class nothing is printed and the bound is 1e-7); then each class whose determinant is not
/// above 0 or that has no inverse (fixed), or is ill-conditioned (few examples and a determinant
/// under 0.1, or one under the bound with fewer than four times the parameters' examples:
/// regularized), has the mean variances added to its diagonal; a class still at 1e-7 or under is
/// told (`warning: regularization of node (<j>) label <name> failed`); then the two counts.
///
/// FS-1684: FreeSurfer asks for the inverse of the last class with enough training (`m_cov`), not of the
/// class itself, and without such a class ends with an error (`MatrixInverse: NULL input matrix!`).
fn fix_singular_covariances(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    gcsa: &mut Gcsa,
) -> Result<(), Fatal> {
    let ni = gcsa.ninputs;
    let nparams = (ni * (ni + 1)) / 2 + ni;
    let mut vars = vec![0f64; ni as usize];
    let mut num = 0i32;
    let mut last = None;
    for j in 0..gcsa.gc_nodes.len() {
        for n in 0..gcsa.gc_nodes[j].gcs.len() {
            let gcs = &gcsa.gc_nodes[j].gcs[n];
            let det = f64::from(matrix_determinant(g, io.err, &gcs.m_cov));
            if (gcs.total_training == 0 && det > 1.0)
                || f64::from(gcs.total_training.wrapping_mul(ni)) > 2.5 * f64::from(nparams)
            {
                for (r, v) in vars.iter_mut().enumerate() {
                    let r = r as i32 + 1;
                    *v = add64(*v, f64::from(gcs.m_cov.relt(r, r)));
                }
                last = Some((j, n));
                num += 1;
            }
        }
    }
    let mut min_det = MIN_DET;
    if num >= 1 {
        let _ = write!(io.out, "average std = ");
        min_det = 1.0;
        for v in &mut vars {
            *v = div64(*v, f64::from(num as f32));
            let _ = write!(io.out, "{} ", fmt_f(v.sqrt(), 2, 1));
            min_det *= *v;
        }
        // `pow(100.0, ninputs)`: exact up to 10 inputs
        min_det /= (0..ni).fold(1.0f64, |p, _| p * 100.0);
        let _ = writeln!(
            io.out,
            "  using min determinant for regularization = {}",
            fmt_f(min_det, 2, 3)
        );
    }
    let (mut fixed, mut regularized) = (0, 0);
    for j in 0..gcsa.gc_nodes.len() {
        for n in 0..gcsa.gc_nodes[j].gcs.len() {
            let det = f64::from(matrix_determinant(
                g,
                io.err,
                &gcsa.gc_nodes[j].gcs[n].m_cov,
            ));
            let own = matrix_inverse(
                g,
                io.out,
                io.err,
                Some(&gcsa.gc_nodes[j].gcs[n].m_cov),
                None,
            )?
            .is_null();
            let other = match last {
                Some((a, b)) => {
                    let m = &gcsa.gc_nodes[a].gcs[b].m_cov;
                    Some(matrix_inverse(g, io.out, io.err, Some(m), None)?.is_null())
                }
                None => None,
            };
            if other != Some(own) && (other.is_none() || det > 0.0) {
                g.notices.add(
                    &FS_1684,
                    "GCSAread: the test for a class without an inverse is made on the class itself \
                     (FreeSurfer tests the last class with enough training, and ends with an error \
                     when there is none)",
                );
            }
            let singular = if g.notices.reproduce() {
                match other {
                    Some(s) => s,
                    None => {
                        matrix_inverse(g, io.out, io.err, None, None)?;
                        return Err(Fatal::Exit(1));
                    }
                }
            } else {
                own
            };
            let gcs = &mut gcsa.gc_nodes[j].gcs[n];
            let ill = (gcs.total_training.wrapping_mul(ni) < 2 * nparams && det < 0.1)
                || (det < min_det && gcs.total_training < 4 * nparams);
            if det <= 0.0 || singular || ill {
                if det <= 0.0 || singular {
                    fixed += 1;
                } else {
                    regularized += 1;
                }
                gcs.regularized = true;
                for (r, v) in vars.iter().enumerate() {
                    let r = r as i32 + 1;
                    let x = gcs.m_cov.relt_mut(r, r);
                    *x = add64(f64::from(*x), *v) as f32;
                }
            }
            let det = f64::from(matrix_determinant(g, io.err, &gcs.m_cov));
            let none = matrix_inverse(g, io.out, io.err, Some(&gcs.m_cov), None)?.is_null();
            if det <= MIN_DET || none {
                let label = gcsa.gc_nodes[j].labels[n];
                let (name, _) =
                    annotation_to_name(g, io.env, io.out, io.err, dir, &mut sg.atable, label);
                let _ = io.out.write_all(
                    &[
                        format!("warning: regularization of node ({j}) label ").as_bytes(),
                        &name,
                        b" failed\n",
                    ]
                    .concat(),
                );
            }
        }
    }
    let _ = writeln!(
        io.out,
        "{fixed} singular and {regularized} ill-conditioned covariance matrices regularized"
    );
    Ok(())
}

/// `GCSAsetCovariancesToIdentity(gcsa)`.
pub fn set_covariances_to_identity(
    g: &mut Globals,
    io: &mut Io,
    gcsa: &mut Gcsa,
) -> Result<(), Fatal> {
    let ni = gcsa.ninputs;
    for node in &mut gcsa.gc_nodes {
        for gcs in &mut node.gcs {
            matrix_identity(g, io.out, io.err, ni, Some(&mut gcs.m_cov))?;
        }
    }
    Ok(())
}

/// The vertex of `mht`'s surface nearest to each position asked for, on the run's threads: the plain
/// search's answers (`MHTfindClosestVertexNoXYZ`), with its messages and notices when it has any.
fn nearest(
    g: &mut Globals,
    io: &mut Io,
    mht: &Mht,
    surf: &Mris,
    at: &[[f32; 3]],
) -> Result<Vec<i32>, Fatal> {
    let pos = mht.vertex_positions(surf);
    let one = |g: &mut Globals, err: &mut dyn Write, p: [f32; 3]| match &pos {
        Some(pos) => mht.find_closest_vertex_no_xyz_at(g, err, surf, pos, p),
        None => mht.find_closest_vertex_no_xyz(g, err, surf, p),
    };
    let nt = g.threads.max(1);
    if nt > 1 && at.len() >= par::MIN_PARALLEL {
        let known = g.notices.as_slice().len();
        let jobs = (0..nt)
            .map(|k| {
                let part = &at[k * at.len() / nt..(k + 1) * at.len() / nt];
                let one = &one;
                let mut g = g.clone();
                Box::new(move || {
                    let mut err = Vec::new();
                    let mut found = Vec::with_capacity(part.len());
                    for &p in part {
                        match one(&mut g, &mut err, p) {
                            Ok((v, _)) => found.push(v),
                            Err(_) => return None,
                        }
                    }
                    (err.is_empty() && g.notices.as_slice().len() == known).then_some(found)
                }) as par::Job<'_, Option<Vec<i32>>>
            })
            .collect();
        let parts: Option<Vec<Vec<i32>>> = par::run_all(nt, jobs).into_iter().collect();
        if let Some(parts) = parts {
            return Ok(parts.concat());
        }
        // (a message or a notice: searched again in order, so that they come as FreeSurfer's)
    }
    at.iter()
        .map(|&p| one(g, io.err, p).map(|(v, _)| v))
        .collect()
}

impl Gcsa {
    /// The places of prior node `k`'s labels.
    fn cp_range(&self, k: usize) -> std::ops::Range<usize> {
        self.cp_first[k]..self.cp_first[k + 1]
    }

    fn inputs_of(&self, g: &mut Globals, io: &mut Io, vno: usize) -> Result<Vec<f64>, Fatal> {
        let m = self.inputvals.as_ref().expect("the surface's inputs");
        (0..m.nframes)
            .map(|n| {
                Ok(f64::from(mri_get_vox_val(
                    g, io.err, m, vno as i32, 0, 0, n, 0,
                )?))
            })
            .collect()
    }

    /// The vertices' nodes and the classes' numbers for `mris` at its current positions
    /// (`GCSAsourceToPriorVertex`, then `GCSAsourceToClassifierVertex` of the node found). FS-1688: a
    /// vertex with no node in the search's reach.
    pub fn nodes(&self, g: &mut Globals, io: &mut Io, mris: &Mris) -> Result<Nodes, Fatal> {
        let at: Vec<[f32; 3]> = (0..nverts(mris))
            .map(|v| {
                let v = mris.vertex(v);
                [v.x, v.y, v.z]
            })
            .collect();
        let prior = nearest(g, io, &self.mht_priors, &self.mris_priors, &at)?;
        let mut used = vec![false; nverts(&self.mris_priors)];
        for &p in &prior {
            if let Ok(p) = usize::try_from(p) {
                used[p] = true;
            }
        }
        let list: Vec<usize> = (0..used.len()).filter(|&k| used[k]).collect();
        let at: Vec<[f32; 3]> = list
            .iter()
            .map(|&k| {
                let v = self.mris_priors.vertex(k);
                [v.x, v.y, v.z]
            })
            .collect();
        let found = nearest(g, io, &self.mht_classifiers, &self.mris_classifiers, &at)?;
        let mut classifier = vec![-2; used.len()];
        for (&k, &c) in list.iter().zip(&found) {
            classifier[k] = c;
        }
        if let Some(v) = prior
            .iter()
            .position(|&p| p < 0)
            .or_else(|| prior.iter().position(|&p| classifier[p as usize] < 0))
        {
            g.notices.add(
                &FS_1688,
                format!(
                    "vertex {v} has no node of the atlas's sphere within reach (FreeSurfer reads \
                     before its tables and crashes)"
                ),
            );
            if g.notices.reproduce() {
                return Err(crash());
            }
            let m =
                format!("GCSA: vertex {v} of the spherical surface is not near the atlas's sphere");
            log::error_exit(g, io.err, ERROR_BADPARM, &m)?;
            return Err(Fatal::Exit(1));
        }
        let original = g.original_rounding();
        let mut classes = Vec::with_capacity(self.gc_nodes.len());
        for node in &self.gc_nodes {
            let mut of = Vec::with_capacity(node.gcs.len());
            for gcs in &node.gcs {
                let det = f64::from(matrix_determinant(g, io.err, &gcs.m_cov));
                let inv = matrix_inverse(g, io.out, io.err, Some(&gcs.m_cov), None)?.into_new();
                of.push(Class {
                    means: gcs.v_means.data()[..self.ninputs as usize].to_vec(),
                    inv: inv.map(|m| m.data()[..(self.ninputs * self.ninputs) as usize].to_vec()),
                    det,
                    half_log_det: mul64(0.5, ln(original, det)),
                });
            }
            classes.push(of);
        }
        let mut gc_of_cp = vec![u32::MAX; self.cps.len()];
        let mut log_prior = vec![0.0; self.cps.len()];
        let mut log_nbr = vec![0.0; self.nbr_priors.len()];
        for &k in &list {
            let node = &self.gc_nodes[classifier[k] as usize];
            for c in self.cp_range(k) {
                if let Some(n) = node.find(self.cp_labels[c]) {
                    gc_of_cp[c] = n as u32;
                }
                let cp = &self.cps[c];
                log_prior[c] = ln(original, f64::from(cp.prior));
                for j in cp.range(0).start..cp.range(DIRECTIONS - 1).end {
                    let p = f64::from(self.nbr_priors[j]);
                    log_nbr[j] = if fzero(p) {
                        BIG_AND_NEGATIVE
                    } else {
                        ln(original, p)
                    };
                }
            }
        }
        Ok(Nodes {
            prior,
            classifier,
            classes,
            gc_of_cp,
            log_prior,
            log_nbr,
        })
    }
}

/// `VectorDot(v_x, MatrixMultiply(inv, v_x))` with `v_x` the means less the inputs, all in `float`.
fn mahalanobis(means: &[f32], inv: &[f32], inputs: &[f64], x: &mut Vec<f32>) -> f32 {
    x.clear();
    x.extend(
        means
            .iter()
            .zip(inputs)
            .map(|(&m, &i)| sub64(f64::from(m), i) as f32),
    );
    let n = x.len();
    let mut dot = 0.0f32;
    for r in 0..n {
        let p = dot_float(&inv[r * n..(r + 1) * n], x);
        dot = add(dot, larmorx_freesurfer_core::sse::mul(x[r], p));
    }
    dot
}

/// What [`classify`] gives beside the label: the posterior, the likelihood's share and the prior of the
/// best class.
pub type Probabilities = [f64; 3];

/// `GCSANclassify(gcsan, cpn, v_inputs, ninputs, pprob, exclude_list, nexcluded, vno)` for a vertex of prior
/// node `node`: the label of the largest `prior * exp(-0.5 d) / sqrt(det)`, `d` the inputs' distance
/// from the class's means in its covariance, over the node's labels not excluded, in their order (the
/// first of equals); -1 when none is left. A label without a class at the classifier node gives
/// `GCSANclassify: could not find GCS for node <n>!` and is passed over. A covariance without an
/// inverse is printed and used with 0.1 added to its diagonal.
#[allow(clippy::too_many_arguments)]
fn classify(
    g: &mut Globals,
    io: &mut Io,
    gcsa: &Gcsa,
    nodes: &Nodes,
    node: usize,
    inputs: &[f64],
    exclude: &[i32],
    vno: usize,
) -> Result<(i32, Probabilities), Fatal> {
    let gnode = nodes.classifier[node] as usize;
    let original = g.original_rounding();
    let (mut ptotal, mut max_p, mut sumpl) = (0.0f64, -10000.0f64, 0.0f64);
    let (mut best_label, mut best_prior, mut best_plike) = (-1, 0.0f64, 0.0f64);
    // (`fflush(stdout)` at each label: what a crash after it keeps)
    let _ = io.out.flush();
    let mut x = Vec::new();
    for (n, c) in gcsa.cp_range(node).enumerate() {
        let label = gcsa.cp_labels[c];
        if exclude.contains(&label) {
            continue;
        }
        let prior = gcsa.cps[c].prior;
        let gc = nodes.gc_of_cp[c];
        if gc == u32::MAX {
            log::error_printf(
                g,
                io.err,
                ERROR_BADPARM,
                &format!("GCSANclassify: could not find GCS for node {n}!"),
            );
            continue;
        }
        let class = &nodes.classes[gnode][gc as usize];
        let regular;
        let inv = match &class.inv {
            Some(i) => i,
            None => {
                let cov = &gcsa.gc_nodes[gnode].gcs[gc as usize].m_cov;
                let _ = writeln!(io.err, "Singular matrix in GCSAclassify,vno=-1,n={n}:");
                let mut text = Vec::new();
                matrix_print(g, Some(&mut text), io.out, io.err, Some(cov), 5);
                let _ = io.err.write_all(&text);
                let mut m = cov.clone();
                for r in 1..=gcsa.ninputs {
                    *m.relt_mut(r, r) = add(0.1f32, m.relt(r, r));
                }
                let Some(i) = matrix_inverse(g, io.out, io.err, Some(&m), None)?.into_new() else {
                    log::error_exit(
                        g,
                        io.err,
                        ERROR_BADPARM,
                        "GCSANclassify: could not regularize matrix",
                    )?;
                    return Err(Fatal::Exit(1));
                };
                regular = i.data()[..(gcsa.ninputs * gcsa.ninputs) as usize].to_vec();
                &regular
            }
        };
        let proj = f64::from(mahalanobis(&class.means, inv, inputs, &mut x));
        let e = mul64(-0.5, proj);
        let e = if original {
            math::exp_glibc(e)
        } else {
            math::exp(e)
        };
        // (`errno`: `exp` of a finite number that gives 0, `sqrt` below 0)
        if e == 0.0 && proj.is_finite() {
            g.errno = ERANGE;
        }
        if class.det < 0.0 {
            g.errno = EDOM;
        }
        let plikelihood = div64(e, larmorx_freesurfer_core::sse::sqrt64(class.det));
        let p = mul64(f64::from(prior), plikelihood);
        ptotal = add64(ptotal, p);
        sumpl = add64(sumpl, plikelihood);
        if vno as i64 == i64::from(g.gdiag_no) {
            let f = |v: f64| fmt_f(v, 8, 4);
            let cov = &gcsa.gc_nodes[gnode].gcs[gc as usize].m_cov;
            let _ = writeln!(
                io.out,
                "#@# vno={vno} n={n} annot={label} in={} mu={}; cvar={};  d={}; det={}; proj={}; pl={}; ppost={}; prior={}",
                f(inputs[0]),
                f(f64::from(class.means[0])),
                f(f64::from(cov.relt(1, 1))),
                f(f64::from(x[0])),
                f(class.det),
                f(proj),
                f(plikelihood),
                f(p),
                f(f64::from(prior))
            );
            let _ = io.out.flush();
        }
        if p > max_p {
            max_p = p;
            best_label = label;
            best_prior = f64::from(prior);
            best_plike = plikelihood;
        }
    }
    if ptotal == 0.0 {
        ptotal = 10e10;
    }
    if sumpl == 0.0 {
        sumpl = 10e10;
    }
    if max_p < 0.0 {
        max_p = 0.0;
    }
    Ok((
        best_label,
        [div64(max_p, ptotal), div64(best_plike, sumpl), best_prior],
    ))
}

/// The name the program's annotation table gives (`annotation_to_name(annotation, NULL)`).
fn name_of(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    annotation: i32,
) -> String {
    let (n, _) = annotation_to_name(g, io.env, io.out, io.err, dir, &mut sg.atable, annotation);
    String::from_utf8_lossy(&n).into_owned()
}

/// `GCSAlabel(gcsa, mris)`: each unripped vertex classified at its nodes ([`classify`]); its three
/// probabilities in a volume of one voxel per vertex (`float`, 3 frames).
pub fn gcsa_label(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    gcsa: &Gcsa,
    nodes: &Nodes,
    mris: &mut Mris,
) -> Result<Mri, Fatal> {
    let mut probabilities =
        mri_alloc_sequence(g, io.out, io.err, mris.nvertices, 1, 1, MRI_FLOAT, 3)?;
    for vno in 0..nverts(mris) {
        if mris.vertex(vno).ripflag != 0 {
            continue;
        }
        let inputs = gcsa.inputs_of(g, io, vno)?;
        let node = nodes.prior[vno] as usize;
        let (label, p) = classify(g, io, gcsa, nodes, node, &inputs, &[], vno)?;
        mris.vertex_mut(vno).annotation = label;
        for (k, &p) in p.iter().enumerate() {
            mri_set_vox_val(
                g,
                io.err,
                &mut probabilities,
                vno as i32,
                0,
                0,
                k as i32,
                p as f32,
                0,
            )?;
        }
        if vno as i64 == i64::from(g.gdiag_no) {
            if gcsa.ninputs == 2 {
                let v = mris.vertex(vno);
                let (a, b) = (f64::from(v.val), f64::from(v.val2));
                let name = name_of(g, sg, io, dir, label);
                let index =
                    annotation_to_index(g, io.env, io.out, io.err, dir, &mut sg.atable, label);
                let _ = writeln!(
                    io.out,
                    "v {vno}: inputs ({}, {}), label={name} ({index}, {label})",
                    fmt_f(a, 2, 2),
                    fmt_f(b, 2, 2)
                );
            }
            for (n, c) in gcsa.cp_range(node).enumerate() {
                let label = gcsa.cp_labels[c];
                let gc = nodes.gc_of_cp[c];
                let name = name_of(g, sg, io, dir, label);
                let _ = writeln!(
                    io.out,
                    "label {name} ({n}) [{label}], p={}, means:",
                    fmt_f(f64::from(gcsa.cps[c].prior), 2, 4)
                );
                if gc == u32::MAX {
                    g.notices.add(
                        &FS_1697,
                        format!(
                            "vertex {vno}, told step by step: its label {label} has no class (FreeSurfer \
                             reads the means of one that is not there and crashes)"
                        ),
                    );
                    if g.notices.reproduce() {
                        return Err(crash());
                    }
                    let _ = writeln!(io.out, "none");
                    continue;
                }
                let m = &gcsa.gc_nodes[nodes.classifier[node] as usize].gcs[gc as usize].v_means;
                let mut text = Vec::new();
                matrix_print(g, Some(&mut text), io.out, io.err, Some(m), 5);
                let _ = io.out.write_all(&text);
            }
        }
    }
    Ok(probabilities)
}

/// `MRIScomputeVertexPermutation(mris, indices)`: the vertices in a random order: each place in turn
/// exchanged with the one `randomNumber(0, nvertices - 0.0001)` names.
fn vertex_permutation(g: &mut Globals, io: &mut Io, nvertices: usize) -> Result<Vec<usize>, Fatal> {
    let mut indices: Vec<usize> = (0..nvertices).collect();
    let hi = nvertices as f64 - 0.0001;
    for i in 0..nvertices {
        let k = random_number(g, io.env, io.out, io.err, 0.0, hi)? as usize;
        indices.swap(k.min(nvertices - 1), i);
    }
    Ok(indices)
}

/// The surface as the Markov field's likelihoods read it: each vertex's neighbours, one after the
/// other, with the direction of each edge.
struct Edges {
    first: Vec<usize>,
    to: Vec<u32>,
    /// `edge_to_index(v, vn)`: 0 along the vertex's first principal direction, 2 along the second.
    direction: Vec<u8>,
}

impl Edges {
    fn new(mris: &Mris) -> Edges {
        let nv = nverts(mris);
        let mut e = Edges {
            first: Vec::with_capacity(nv + 1),
            to: Vec::with_capacity(6 * nv),
            direction: Vec::with_capacity(6 * nv),
        };
        e.first.push(0);
        for vno in 0..nv {
            let vt = mris.topology(vno);
            let v = mris.vertex(vno);
            let n = usize::try_from(vt.vnum).unwrap_or(0);
            for &w in vt.v.as_deref().unwrap_or(&[]).iter().take(n) {
                let vn = mris.vertex(w as usize);
                let (dx, dy, dz) = (vn.origx - v.origx, vn.origy - v.origy, vn.origz - v.origz);
                let dot1 = dx * v.e1x + dy * v.e1y + dz * v.e1z;
                let dot2 = dx * v.e2x + dy * v.e2y + dz * v.e2z;
                e.to.push(w as u32);
                e.direction
                    .push(if dot1.abs() > dot2.abs() { 0 } else { 2 });
            }
            e.first.push(e.to.len());
        }
        e
    }

    fn of(&self, vno: usize) -> std::ops::Range<usize> {
        self.first[vno]..self.first[vno + 1]
    }
}

/// The Markov field's likelihoods on a surface.
struct Field<'a> {
    gcsa: &'a Gcsa,
    nodes: &'a Nodes,
    edges: &'a Edges,
    x: Vec<f32>,
}

/// A vertex's class under a label: the places of its prior and of its likelihood, and the part of the
/// logarithm its neighbours do not change (`None`: the label never occurred there).
type Term = Option<(usize, f64)>;

impl Field<'_> {
    /// `gcsaVertexGibbsLogLikelihood`'s first half: vertex `vno` under `label`, with `inputs`.
    fn term(
        &mut self,
        g: &mut Globals,
        io: &mut Io,
        vno: usize,
        label: i32,
        inputs: &[f64],
    ) -> Result<Term, Fatal> {
        let node = self.nodes.prior[vno] as usize;
        let range = self.gcsa.cp_range(node);
        let Some(np) = self.gcsa.cp_labels[range.clone()]
            .iter()
            .position(|&l| l == label)
        else {
            return Ok(None);
        };
        let c = range.start + np;
        let gc = self.nodes.gc_of_cp[c];
        if gc == u32::MAX {
            return Ok(None);
        }
        let class = &self.nodes.classes[self.nodes.classifier[node] as usize][gc as usize];
        let Some(inv) = &class.inv else {
            log::error_exit(
                g,
                io.err,
                ERROR_BADPARM,
                "GCSAvertexLogLikelihood: could not invert matrix",
            )?;
            return Err(Fatal::Exit(1));
        };
        let d = mahalanobis(&class.means, inv, inputs, &mut self.x);
        for x in [class.det, f64::from(self.gcsa.cps[c].prior)] {
            let e = ln_errno(x);
            if e != 0 {
                g.errno = e;
            }
        }
        Ok(Some((c, -0.5 * f64::from(d) - class.half_log_det)))
    }

    /// Its second half: `term` with the logarithms of its neighbours' priors under `labels` (`centre`'s
    /// label taken to be `label`) and of its own prior.
    fn likelihood(&self, vno: usize, term: Term, labels: &[i32], centre: usize, label: i32) -> f64 {
        let Some((c, ll)) = term else {
            return BIG_AND_NEGATIVE;
        };
        let cp = &self.gcsa.cps[c];
        let ranges = [cp.range(0), cp.range(2)];
        let mut nbr_prior = 0.0f64;
        for e in self.edges.of(vno) {
            let w = self.edges.to[e] as usize;
            let l = if w == centre { label } else { labels[w] };
            let r = &ranges[usize::from(self.edges.direction[e] != 0)];
            nbr_prior += match self.gcsa.nbr_labels[r.clone()].iter().position(|&x| x == l) {
                Some(j) => self.nodes.log_nbr[r.start + j],
                None => BIG_AND_NEGATIVE,
            };
        }
        // (`gibbs_coef` is 1 in every call)
        ll + (nbr_prior + self.nodes.log_prior[c])
    }

    /// `gcsaNbhdGibbsLogLikelihood(gcsa, mris, v_inputs, vno, 1.0, label)`: the vertex's likelihood under
    /// `label` and its neighbours' (each with this vertex's inputs), in order. `nbr`: the
    /// neighbours' terms, the same for every label tried ([`Field::neighbours`]).
    #[allow(clippy::too_many_arguments)]
    fn neighbourhood(
        &mut self,
        g: &mut Globals,
        io: &mut Io,
        inputs: &[f64],
        vno: usize,
        label: i32,
        labels: &[i32],
        nbr: &[Term],
    ) -> Result<f64, Fatal> {
        let own = self.term(g, io, vno, label, inputs)?;
        let mut total = self.likelihood(vno, own, labels, vno, label);
        for (e, &t) in self.edges.of(vno).zip(nbr) {
            let w = self.edges.to[e] as usize;
            total += self.likelihood(w, t, labels, vno, label);
        }
        Ok(total)
    }

    /// The neighbours' terms for the vertex's inputs. (A vertex that is its own neighbour takes
    /// the label tried, which this does not know: `None` then, and the caller asks again.)
    fn neighbours(
        &mut self,
        g: &mut Globals,
        io: &mut Io,
        inputs: &[f64],
        vno: usize,
        labels: &[i32],
        nbr: &mut Vec<Term>,
    ) -> Result<(), Fatal> {
        nbr.clear();
        for e in self.edges.of(vno) {
            let w = self.edges.to[e] as usize;
            let t = self.term(g, io, w, labels[w], inputs)?;
            nbr.push(t);
        }
        Ok(())
    }
}

/// The snapshots `mris_ca_label -w` asks for (`gcsa_write_iterations`, `gcsa_write_fname`).
#[derive(Clone, Debug, Default)]
pub struct Snapshots {
    pub every: i32,
    pub fname: String,
}

/// The surface's annotations as they are now, written as a snapshot (`writing snapshot to <name>...`).
#[allow(clippy::too_many_arguments)]
pub fn snapshot(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    name: &str,
) -> Result<(), Fatal> {
    let _ = writeln!(io.out, "writing snapshot to {name}...");
    annot::write_annotation(g, sg, io, dir, mris, name, true)?;
    Ok(())
}

fn labels_of(mris: &Mris) -> Vec<i32> {
    (0..nverts(mris))
        .map(|v| mris.vertex(v).annotation)
        .collect()
}

fn put_labels(mris: &mut Mris, labels: &[i32]) {
    for (vno, &l) in labels.iter().enumerate() {
        mris.vertex_mut(vno).annotation = l;
    }
}

/// `GCSAreclassifyUsingGibbsPriors(gcsa, mris)`: passes over the vertices in a random order until one
/// changes nothing: each marked vertex (all at first; later those that changed and their neighbours)
/// with more than one label at its prior node takes the label of the largest neighbourhood
/// likelihood ([`Field::neighbourhood`]), its own first, then the node's in their order. `<k>:
/// <changed> changed, <examined> examined...` on standard output after each. Snapshots before
/// the first pass and after every `every`-th.
#[allow(clippy::too_many_arguments)]
pub fn reclassify_using_gibbs_priors(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    gcsa: &Gcsa,
    nodes: &Nodes,
    mris: &mut Mris,
    snapshots: &Snapshots,
) -> Result<(), Fatal> {
    let nv = nverts(mris);
    let mut niter = 0;
    if snapshots.every != 0 {
        let name = format!("{}{niter:03}.annot", snapshots.fname);
        snapshot(g, sg, io, dir, mris, &name)?;
    }
    let edges = Edges::new(mris);
    let mut field = Field {
        gcsa,
        nodes,
        edges: &edges,
        x: Vec::new(),
    };
    let mut labels = labels_of(mris);
    let mut marked = vec![1u8; nv];
    let mut nbr = Vec::new();
    loop {
        let (mut nchanged, mut examined) = (0, 0);
        let indices = vertex_permutation(g, io, nv)?;
        for vno in indices {
            if marked[vno] == 0 {
                continue;
            }
            marked[vno] = 0;
            examined += 1;
            let node = nodes.prior[vno] as usize;
            let range = gcsa.cp_range(node);
            if range.len() <= 1 {
                continue;
            }
            let inputs = gcsa.inputs_of(g, io, vno)?;
            let old_label = labels[vno];
            let mut best_label = old_label;
            let shown = vno as i64 == i64::from(g.gdiag_no);
            if shown {
                let _ = writeln!(io.out, "reclassifying vertex {vno}...");
            }
            field.neighbours(g, io, &inputs, vno, &labels, &mut nbr)?;
            let mut max_ll = field.neighbourhood(g, io, &inputs, vno, old_label, &labels, &nbr)?;
            for c in range {
                let label = gcsa.cp_labels[c];
                let ll = field.neighbourhood(g, io, &inputs, vno, label, &labels, &nbr)?;
                if shown {
                    let name = name_of(g, sg, io, dir, label);
                    let index =
                        annotation_to_index(g, io.env, io.out, io.err, dir, &mut sg.atable, label);
                    let _ = writeln!(
                        io.out,
                        "\tlabel {name} ({label}, {index}): ll={}",
                        fmt_f(ll, 2, 3)
                    );
                }
                if ll > max_ll {
                    max_ll = ll;
                    best_label = label;
                    if shown {
                        let name = name_of(g, sg, io, dir, label);
                        let _ = writeln!(io.out, "\tlabel {name} NEW MAX");
                    }
                }
            }
            if best_label != old_label {
                if shown {
                    let from = name_of(g, sg, io, dir, old_label);
                    let to = name_of(g, sg, io, dir, best_label);
                    let _ = writeln!(
                        io.out,
                        "v {vno}: label changed from {from} ({old_label}) to {to} ({best_label})"
                    );
                }
                marked[vno] = 1;
                nchanged += 1;
                labels[vno] = best_label;
            }
        }
        let _ = writeln!(
            io.out,
            "{niter:03}: {nchanged:6} changed, {examined} examined..."
        );
        niter += 1;
        if snapshots.every != 0 && niter % snapshots.every == 0 {
            put_labels(mris, &labels);
            let name = format!("{}{niter:03}.annot", snapshots.fname);
            snapshot(g, sg, io, dir, mris, &name)?;
        }
        for vno in 0..nv {
            if marked[vno] != 1 {
                continue;
            }
            for e in edges.of(vno) {
                let w = edges.to[e] as usize;
                if marked[w] != 1 {
                    marked[w] = 2;
                }
            }
        }
        if nchanged == 0 {
            break;
        }
    }
    put_labels(mris, &labels);
    for (vno, &m) in marked.iter().enumerate() {
        mris.vertex_mut(vno).marked = i16::from(m);
    }
    Ok(())
}

/// `GCSArelabelWithAseg(gcsa, mris, mri_aseg)`: each unripped vertex by the aseg's label at its original
/// position (its nearest voxel): in the corpus callosum it takes the colour table's
/// `corpuscallosum` (else `Medial_wall`); in a lateral ventricle, the thalamus or a caudate its
/// `Medial_wall` (else `unknown`); elsewhere a vertex labelled `corpuscallosum` takes its second
/// most likely label ([`classify`]). `<n> labels changed using aseg` on standard output.
pub fn relabel_with_aseg(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    gcsa: &Gcsa,
    nodes: &Nodes,
    mris: &mut Mris,
    aseg: &Mri,
) -> Result<(), Fatal> {
    let Some(ct) = mris.ct.clone() else {
        return relabel_without_table(g, sg, io, mris, aseg);
    };
    let mut find = |name: &str| ctab_find_name(g, &ct, name.as_bytes());
    let cc = match find("corpuscallosum") {
        i if i >= 0 => i,
        _ => find("Medial_wall"),
    };
    let wall = match find("Medial_wall") {
        i if i >= 0 => i,
        _ => find("unknown"),
    };
    let mut changed = 0;
    for vno in 0..nverts(mris) {
        if mris.vertex(vno).ripflag != 0 {
            continue;
        }
        let [x, y, z] = props11::orig_vertex_to_voxel(g, sg, io, mris, mris.vertex(vno), aseg)?;
        let [x, y, z] = [x, y, z].map(|c| nint(g, c));
        let label = mri_get_vox_val(g, io.err, aseg, x, y, z, 0, 0)? as i32;
        let old_index = ctab_find_annotation(&ct, mris.vertex(vno).annotation);
        let index = if is_cc(label) {
            cc
        } else if is_lat_vent(label) || is_thalamus(label) || is_caudate(label) {
            wall
        } else {
            let name = usize::try_from(old_index)
                .ok()
                .and_then(|i| ct.entries[i].as_ref())
                .map(|e| String::from_utf8_lossy(&e.name).into_owned());
            if let Some(name) = name
                && stricmp(g, &name, "corpuscallosum") == 0
            {
                let own = ctab_annotation_at_index(g, io.err, &ct, old_index).unwrap_or(0);
                let inputs = gcsa.inputs_of(g, io, vno)?;
                let node = nodes.prior[vno] as usize;
                let (label, _) = classify(g, io, gcsa, nodes, node, &inputs, &[own], vno)?;
                if label != mris.vertex(vno).annotation {
                    changed += 1;
                    mris.vertex_mut(vno).annotation = label;
                }
            }
            continue;
        };
        if index != old_index && index >= 0 {
            if let Ok(a) = ctab_annotation_at_index(g, io.err, &ct, index) {
                mris.vertex_mut(vno).annotation = a;
            }
            changed += 1;
        }
    }
    let _ = writeln!(io.out, "{changed} labels changed using aseg");
    Ok(())
}

/// [`relabel_with_aseg`] of a surface without a colour table (FS-1686): FreeSurfer's lookups print their
/// error for every vertex and give no index, so no annotation changes; the count it prints then
/// depends on what its memory held for the index (0 here: an index below 0, as when nothing is
/// found). By default an error.
fn relabel_without_table(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &Mris,
    aseg: &Mri,
) -> Result<(), Fatal> {
    g.notices.add(
        &FS_1686,
        "the atlas has no colour table: the aseg cannot correct the midline's labels (FreeSurfer \
         prints an error for every vertex and changes none)",
    );
    if !g.notices.reproduce() {
        log::error_exit(
            g,
            io.err,
            ERROR_BADPARM,
            "GCSArelabelWithAseg: the atlas has no color table",
        )?;
        return Err(Fatal::Exit(1));
    }
    for vno in 0..nverts(mris) {
        if mris.vertex(vno).ripflag != 0 {
            continue;
        }
        let p = props11::orig_vertex_to_voxel(g, sg, io, mris, mris.vertex(vno), aseg)?;
        let [x, y, z] = p.map(|c| nint(g, c));
        let label = mri_get_vox_val(g, io.err, aseg, x, y, z, 0, 0)? as i32;
        let mut say = |what: &str| {
            log::error_printf(g, io.err, ERROR_BADPARM, &format!("{what}: ct was NULL"));
        };
        say("CTABfindAnnotation");
        if is_cc(label) || is_lat_vent(label) || is_thalamus(label) || is_caudate(label) {
            say("CTABfindName");
            say("CTABfindName");
        }
    }
    let _ = writeln!(io.out, "0 labels changed using aseg");
    Ok(())
}

/// `GCSAreclassifyMarked(gcsa, mris, mark, exclude_list, nexcluded)`: each unripped vertex marked `mark`
/// takes its most likely label not excluded ([`classify`]; its mark then 0); then, until a pass
/// changes nothing, each vertex still marked takes the annotation of its first neighbour that is
/// not marked, has one above 0 and not excluded. `<n> labels changed in reclassification.`
#[allow(clippy::too_many_arguments)]
pub fn reclassify_marked(
    g: &mut Globals,
    io: &mut Io,
    gcsa: &Gcsa,
    nodes: &Nodes,
    mris: &mut Mris,
    mark: i16,
    exclude: &[i32],
) -> Result<(), Fatal> {
    let mut changed = 0;
    for vno in 0..nverts(mris) {
        let v = mris.vertex(vno);
        if v.ripflag != 0 || v.marked != mark {
            continue;
        }
        let inputs = gcsa.inputs_of(g, io, vno)?;
        let node = nodes.prior[vno] as usize;
        let (label, _) = classify(g, io, gcsa, nodes, node, &inputs, exclude, vno)?;
        let v = mris.vertex_mut(vno);
        if label >= 0 && label != v.annotation {
            changed += 1;
            v.annotation = label;
            v.marked = 0;
        }
    }
    loop {
        let mut num = 0;
        for vno in 0..nverts(mris) {
            let v = mris.vertex(vno);
            if v.ripflag != 0 || v.marked != mark {
                continue;
            }
            let vt = mris.topology(vno);
            let n = usize::try_from(vt.vnum).unwrap_or(0);
            let found =
                vt.v.as_deref()
                    .unwrap_or(&[])
                    .iter()
                    .take(n)
                    .find_map(|&w| {
                        let vn = mris.vertex(w as usize);
                        (vn.ripflag == 0
                            && vn.marked != mark
                            && vn.annotation > 0
                            && !exclude.contains(&vn.annotation))
                        .then_some(vn.annotation)
                    });
            if let Some(a) = found {
                let v = mris.vertex_mut(vno);
                v.marked = 0;
                v.annotation = a;
                num += 1;
                changed += 1;
            }
        }
        if num == 0 {
            break;
        }
    }
    let _ = writeln!(io.out, "{changed} labels changed in reclassification.");
    Ok(())
}

/// `MRISsegmentAnnotated(mris, &labels, &nlabels, 0)`: the connected pieces of one annotation, each the
/// vertices `LabelFillAnnotated` adds, in its order, from the first vertex (in vertex order) not yet
/// in a piece, not ripped and with an annotation other than 0. The marks end as 1 on every
/// vertex of a piece. FreeSurfer's label of each piece has room for every vertex; its points here
/// are the vertex numbers.
fn segment_annotated(g: &mut Globals, mris: &mut Mris) -> Vec<Vec<usize>> {
    clear_marks(mris);
    let nv = nverts(mris);
    let mut pieces = Vec::new();
    for vno in 0..nv {
        let v = mris.vertex(vno);
        if v.ripflag != 0 || v.annotation == 0 || v.marked != 0 {
            continue;
        }
        let annotation = v.annotation;
        mris.vertex_mut(vno).marked = 1;
        let mut piece = vec![vno];
        let mut n = 0;
        while n < piece.len() && piece.len() < nv {
            let at = piece[n];
            n += 1;
            let vt = mris.topology(at);
            let k = usize::try_from(vt.vnum).unwrap_or(0);
            for i in 0..k {
                let Some(w) = mris
                    .topology(at)
                    .v
                    .as_deref()
                    .and_then(|v| v.get(i))
                    .map(|&w| w as usize)
                else {
                    break;
                };
                let vn = mris.vertex_mut(w);
                if vn.ripflag != 0 || vn.marked != 0 || vn.annotation != annotation {
                    continue;
                }
                vn.marked = 1;
                piece.push(w);
            }
        }
        // (an area that is not a number is not at least 0)
        if piece_area(mris, &piece) >= 0.0 {
            pieces.push(piece);
        }
    }
    let _ = g;
    pieces
}

/// `LabelArea(area, mris)` of a piece: the sum of its unripped vertices' areas, in order.
fn piece_area(mris: &Mris, piece: &[usize]) -> f64 {
    piece.iter().fold(0.0, |t, &vno| {
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            t
        } else {
            add64(t, f64::from(v.area))
        }
    })
}

/// `GCSAreclassifyLabel(gcsa, mris, area)`: until a pass changes nothing, each unripped, unmarked vertex of
/// the piece takes the annotation, among its neighbours' other than the piece's, of the largest
/// neighbourhood likelihood (the first of equals), and is then marked. How many changed.
///
/// FS-1685: FreeSurfer keeps the likelihoods in whole numbers (`int`): two labels within one unit of
/// each other are equal and the first neighbour's wins.
#[allow(clippy::too_many_arguments)]
fn reclassify_label(
    g: &mut Globals,
    io: &mut Io,
    field: &mut Field,
    mris: &mut Mris,
    labels: &mut [i32],
    piece: &[usize],
) -> Result<i32, Fatal> {
    let mut total = 0;
    let annotation = labels[piece[0]];
    let mut nbr = Vec::new();
    loop {
        let mut nchanged = 0;
        for &vno in piece {
            let v = mris.vertex(vno);
            if v.ripflag != 0 || v.marked != 0 {
                continue;
            }
            let inputs = field.gcsa.inputs_of(g, io, vno)?;
            field.neighbours(g, io, &inputs, vno, labels, &mut nbr)?;
            let own = labels[vno];
            // the choice in `double`, and FreeSurfer's in `int`
            let (mut max_ll, mut best) = (10.0 * BIG_AND_NEGATIVE, own);
            let (mut max_int, mut best_int) = (-100_000_000i32, own);
            for e in field.edges.of(vno) {
                let label = labels[field.edges.to[e] as usize];
                if label == annotation {
                    continue;
                }
                let ll = field.neighbourhood(g, io, &inputs, vno, label, labels, &nbr)?;
                if ll > max_ll || best == own {
                    max_ll = ll;
                    best = label;
                }
                let ll = double_to_int_x86(ll);
                if ll > max_int || best_int == own {
                    max_int = ll;
                    best_int = label;
                }
            }
            if best != best_int {
                g.notices.add(
                    &FS_1685,
                    format!(
                        "GCSAreclassifyLabel: vertex {vno} of a small island takes the more likely \
                         of two labels (FreeSurfer compares their likelihoods cut to whole numbers)"
                    ),
                );
                if g.notices.reproduce() {
                    best = best_int;
                }
            }
            if own != best {
                labels[vno] = best;
                mris.vertex_mut(vno).marked = 1;
                nchanged += 1;
            }
        }
        total += nchanged;
        if nchanged == 0 {
            break;
        }
    }
    Ok(total)
}

/// `GCSArelabelIslands(gcsa, mris, max_iter, min_area_frac)`: up to `max_iter + 1` times: the connected
/// pieces ([`segment_annotated`]); per annotation, the pieces smaller than `min_area_frac` of its
/// largest given their neighbours' labels ([`reclassify_label`]); `<k>: <n> total segments, <d>
/// labels (<c> vertices) changed` on standard output; again while a vertex changed.
#[allow(clippy::too_many_arguments)]
pub fn relabel_islands(
    g: &mut Globals,
    io: &mut Io,
    gcsa: &Gcsa,
    nodes: &Nodes,
    mris: &mut Mris,
    max_iter: i32,
    min_area_frac: f32,
) -> Result<(), Fatal> {
    let edges = Edges::new(mris);
    let mut field = Field {
        gcsa,
        nodes,
        edges: &edges,
        x: Vec::new(),
    };
    let mut niter = 0;
    loop {
        let (mut deleted, mut nchanged) = (0, 0);
        let pieces = segment_annotated(g, mris);
        clear_marks(mris);
        let areas: Vec<f64> = pieces.iter().map(|p| piece_area(mris, p)).collect();
        let mut labels = labels_of(mris);
        let mut gone = vec![false; pieces.len()];
        for i in 0..pieces.len() {
            if gone[i] {
                continue;
            }
            let annotation = labels[pieces[i][0]];
            let mut max_area = areas[i];
            for j in i + 1..pieces.len() {
                if !gone[j] && labels[pieces[j][0]] == annotation && areas[j] > max_area {
                    max_area = areas[j];
                }
            }
            for j in i..pieces.len() {
                if gone[j] || labels[pieces[j][0]] != annotation {
                    continue;
                }
                if areas[j] < f64::from(min_area_frac) * max_area {
                    nchanged += reclassify_label(g, io, &mut field, mris, &mut labels, &pieces[j])?;
                    deleted += 1;
                }
                gone[j] = true;
            }
        }
        put_labels(mris, &labels);
        let _ = writeln!(
            io.out,
            "{niter:03}: {} total segments, {deleted} labels ({nchanged} vertices) changed",
            pieces.len()
        );
        if nchanged <= 0 {
            break;
        }
        let again = niter < max_iter;
        niter += 1;
        if !again {
            break;
        }
    }
    Ok(())
}

/// `GCSAbuildMostLikelyLabels(gcsa, mris)`: each unripped vertex the label of the largest prior at the
/// prior node nearest to it (the first of equals).
///
/// FS-1681: FreeSurfer asks its search for a vertex of the atlas's own sphere and gives one of
/// `mris`: an assertion fails and the program ends (`reproduce`).
pub fn build_most_likely_labels(
    g: &mut Globals,
    io: &mut Io,
    gcsa: &Gcsa,
    mris: &mut Mris,
) -> Result<(), Fatal> {
    let Some(first) = (0..nverts(mris)).find(|&v| mris.vertex(v).ripflag == 0) else {
        return Ok(());
    };
    g.notices.add(
        &FS_1681,
        "the most likely labels of a surface: FreeSurfer searches for its vertices among the \
         atlas's own and ends with a failed assertion",
    );
    if g.notices.reproduce() {
        // the vertex's number counted from the other surface's first vertex is out of its range
        gcsa.mht_priors.find_closest_vertex_no2(
            g,
            io.out,
            io.err,
            &gcsa.mris_priors,
            &gcsa.mris_priors,
            -1,
        )?;
    }
    let at: Vec<[f32; 3]> = (first..nverts(mris))
        .map(|v| {
            let v = mris.vertex(v);
            [v.x, v.y, v.z]
        })
        .collect();
    let prior = nearest(g, io, &gcsa.mht_priors, &gcsa.mris_priors, &at)?;
    for (vno, p) in (first..nverts(mris)).zip(prior) {
        if mris.vertex(vno).ripflag != 0 {
            continue;
        }
        let Ok(p) = usize::try_from(p) else {
            continue;
        };
        let range = gcsa.cp_range(p);
        let Some(mut best) = range.clone().next() else {
            continue;
        };
        for c in range.clone() {
            if gcsa.cps[c].prior > gcsa.cps[best].prior {
                best = c;
            }
        }
        if g.gdiag_no > 0 {
            let _ = writeln!(
                io.out,
                "{vno:5}  nl={} max_prior={}  max_label={}",
                range.len(),
                format_double("%g", f64::from(gcsa.cps[best].prior)).unwrap_or_default(),
                gcsa.cp_labels[best]
            );
        }
        mris.vertex_mut(vno).annotation = gcsa.cp_labels[best];
    }
    Ok(())
}

/// `GCSA::load_default_data(surf, subject_name, sulc_only, which_norm)`: the surface's inputs as frames of
/// [`Gcsa::inputvals`]: the mean curvature averaged as the atlas says (and normalized with its flag),
/// then with two inputs the curvature file the atlas names (`MRISreadCurvature`), with three a third.
/// 0; 1 after `GCSA::load_default_data(): ninputs=<n>  must be 1,2,3`; a file's reading error.
///
/// FS-1687: averages asked for the second or third input are refused with a message, but with status
/// 0: FreeSurfer labels the surface with that input all zeros; larmorx ends with the message.
#[allow(clippy::too_many_arguments)]
pub fn load_default_data(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    gcsa: &mut Gcsa,
    surf: &mut Mris,
    sulc_only: bool,
    which_norm: i32,
) -> Result<i32, Fatal> {
    const ME: &str = "GCSA::load_default_data():";
    gcsa.inputvals = None;
    let _ = writeln!(
        io.out,
        "{ME} ninputs={}  sulc_only={} which_norm={which_norm}",
        gcsa.ninputs,
        i32::from(sulc_only)
    );
    if !(1..=3).contains(&gcsa.ninputs) {
        let _ = writeln!(io.out, "{ME} ninputs={}  must be 1,2,3", gcsa.ninputs);
        return Ok(1);
    }
    let mut vals = mri_alloc_sequence(
        g,
        io.out,
        io.err,
        surf.nvertices,
        1,
        1,
        MRI_FLOAT,
        gcsa.ninputs,
    )?;
    let normalize1 = gcsa.inputs[0].flags & GCSA_NORMALIZE != 0;
    let refused = |g: &mut Globals, io: &mut Io, what: &str| {
        let _ = writeln!(io.out, "{ME} {what} > 0");
        g.notices.add(
            &FS_1687,
            "the atlas asks for averages of its second or third input, which the program does not \
             do: FreeSurfer says so and labels the surface with that input at 0",
        );
        i32::from(!g.notices.reproduce())
    };
    if !sulc_only {
        props5::use_mean_curvature(surf);
        props10::mris_average_curvatures(surf, gcsa.inputs[0].navgs);
        if normalize1 {
            let _ = writeln!(io.out, "{ME} normalizing #1, which_norm={which_norm}");
            metric::normalize_curvature(io, surf, which_norm);
        }
        valcopy::copy_curvature_to_values(surf);
        surfmri::copy_mris(g, io, Some(&mut vals), surf, 0, "val")?;
    }
    if gcsa.ninputs > 1 || sulc_only {
        let k = usize::from(!sulc_only);
        // (`-sulc` is compiled out: with one input `inputs[1]` would be the zeros after it)
        let navgs = gcsa.inputs.get(1).map_or(0, |i| i.navgs);
        if navgs > 0 {
            let status = refused(g, io, &format!("input #2 or sulconly navg={navgs}"));
            gcsa.inputvals = Some(vals);
            return Ok(status);
        }
        let name = String::from_utf8_lossy(&gcsa.inputs[k].fname).into_owned();
        let err = curvfile::read_curvature_file(g, sg, io, dir, surf, &name, None, None)?;
        if err != NO_ERROR {
            return Ok(err);
        }
        if gcsa.inputs[k].flags & GCSA_NORMALIZE != 0 || (sulc_only && normalize1) {
            let _ = writeln!(io.out, "{ME} normalizing #2, which_norm={which_norm}");
            metric::normalize_curvature(io, surf, which_norm);
        }
        valcopy::copy_curvature_to_values(surf);
        valcopy::copy_val_to_val2(surf);
        surfmri::copy_mris(g, io, Some(&mut vals), surf, k as i32, "val2")?;
    }
    if gcsa.ninputs > 2 {
        let navgs = gcsa.inputs[2].navgs;
        if navgs > 0 {
            let status = refused(g, io, &format!("input #3 navg={navgs}"));
            gcsa.inputvals = Some(vals);
            return Ok(status);
        }
        let name = String::from_utf8_lossy(&gcsa.inputs[2].fname).into_owned();
        let err = curvfile::read_curvature_file(g, sg, io, dir, surf, &name, None, None)?;
        if err != NO_ERROR {
            return Ok(err);
        }
        if gcsa.inputs[2].flags & GCSA_NORMALIZE != 0 {
            let _ = writeln!(io.out, "{ME} normalizing #3, which_norm={which_norm}");
            metric::normalize_curvature(io, surf, which_norm);
        }
        valcopy::copy_curvature_to_imag_values(surf);
        surfmri::copy_mris(g, io, Some(&mut vals), surf, 2, "imag_val")?;
    }
    gcsa.inputvals = Some(vals);
    Ok(0)
}
