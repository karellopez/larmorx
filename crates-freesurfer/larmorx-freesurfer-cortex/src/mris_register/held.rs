// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_register -L <label> <classifier> <name>` (`mris_register/mris_register.cpp` 1215-1242 and
//! 1360-1404): a label of the subject held where a surface classifier (a `.gcs` file) knows it. An
//! error of the program's own ([`ExternalSse`]) joins the registration's sum: `-E`'s weight (10,000)
//! for each of the label's vertices whose nearest node of the classifier's sphere never held the
//! name's label.

use larmorx_core::defects::{FS_1584, FS_2020, FS_2021, FS_2022};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, ERROR_NOFILE, ERROR_NOMEMORY, Fatal};
use larmorx_freesurfer_deform::external::ExternalSse;
use larmorx_freesurfer_io::colortab::{ctab_annotation_at_index, ctab_find_name};
use larmorx_freesurfer_io::label::label_read;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::gcsa::{Gcsa, gcsa_read};
use larmorx_freesurfer_surf::mhtfind::VertexPositions;
use larmorx_freesurfer_surf::mris::Mris;

use super::main::{NAME, SEGFAULT};

/// `MAX_LABELS`: the program takes one fewer.
const MAX_LABELS: usize = 100;
/// `errno` of a name at address 0.
const EFAULT: i32 = 14;

/// One `-L`: the label's vertices, the classifier, the name's annotation.
pub struct Held {
    vertices: Vec<i32>,
    gcsa: Gcsa,
    /// The nodes' positions, for the searches.
    nodes: Option<VertexPositions>,
    annot: i32,
    /// The arguments, for the errors.
    label: String,
}

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Held({}, {} vertices)", self.label, self.vertices.len())
    }
}

/// The option's three values read, in FreeSurfer's order: the label (`<program>: could not read
/// label file <f>`), the classifier (`could not read GCSA file <f>`), the name in its colour table
/// (`could not map name <n> to index`: FS-2020). Values the arguments end before (`reproduce`
/// only): without a classifier FreeSurfer opens the null name (an error, status 255), without a name
/// it takes the table's first entry and prints its help.
#[allow(clippy::too_many_arguments)]
pub fn read_held(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&std::path::Path>,
    known: usize,
    label: &str,
    classifier: Option<&str>,
    name: Option<&str>,
) -> Result<Held, Fatal> {
    if known >= MAX_LABELS - 1 {
        let m = format!("{NAME}: too many labels specified ({MAX_LABELS} max)");
        log::error_exit(g, io.err, ERROR_NOMEMORY, &m)?;
    }
    let Some(area) = label_read(g, io.env, io.out, io.err, dir, None, label)? else {
        let m = format!("{NAME}: could not read label file {label}");
        log::error_exit(g, io.err, ERROR_NOFILE, &m)?;
        unreachable!("ErrorExit ends the program")
    };
    let Some(classifier) = classifier else {
        g.notices.add(
            &FS_1584,
            format!("{NAME}: option '-L' without its classifier: FreeSurfer opens the null name"),
        );
        g.errno = EFAULT;
        let m = "GCSAread((null)): could not open file";
        log::error_printf(g, io.err, ERROR_NOFILE, m);
        let m = format!("{NAME}: could not read GCSA file (null)");
        log::error_exit(g, io.err, ERROR_NOFILE, &m)?;
        unreachable!("ErrorExit ends the program")
    };
    let Some(gcsa) = gcsa_read(g, sg, io, dir, classifier)? else {
        let m = format!("{NAME}: could not read GCSA file {classifier}");
        log::error_exit(g, io.err, ERROR_NOFILE, &m)?;
        unreachable!("ErrorExit ends the program")
    };
    let annot = annotation(g, io, &gcsa, classifier, name)?;
    let n = usize::try_from(area.n_points).unwrap_or(0);
    let vertices = area.lv.iter().take(n).map(|p| p.vno).collect();
    let nodes = gcsa.mht_priors.vertex_positions(&gcsa.mris_priors);
    Ok(Held {
        vertices,
        gcsa,
        nodes,
        annot,
        label: label.to_owned(),
    })
}

/// `CTABfindName` then `CTABannotationAtIndex`: the name's annotation in the classifier's table.
fn annotation(
    g: &mut Globals,
    io: &mut Io,
    gcsa: &Gcsa,
    classifier: &str,
    name: Option<&str>,
) -> Result<i32, Fatal> {
    let Some(ct) = &gcsa.ct else {
        g.notices.add(
            &FS_2021,
            format!(
                "{NAME} -L: the classifier {classifier} has no colour table to find the name in"
            ),
        );
        if g.notices.reproduce() {
            for m in [
                "CTABfindName: ct was NULL",
                "CTABannotationAtIndex: ct was NULL",
            ] {
                log::error_printf(g, io.err, ERROR_BADPARM, m);
            }
            return Ok(0);
        }
        let m = format!("{NAME}: the classifier {classifier} has no colour table");
        log::error_exit(g, io.err, ERROR_BADPARM, &m)?;
        unreachable!("ErrorExit ends the program")
    };
    let index = match name {
        Some(name) => ctab_find_name(g, ct, name.as_bytes()),
        None => {
            log::error_printf(g, io.err, ERROR_BADPARM, "CTABfindName: name was NULL");
            0
        }
    };
    if index < 0 {
        let name = name.unwrap_or_default();
        g.notices.add(
            &FS_2020,
            format!("{NAME} -L: the classifier {classifier} has no label {name}"),
        );
        let m = if g.notices.reproduce() {
            format!("{NAME}: could not map name {classifier} to index")
        } else {
            format!("{NAME}: could not map name {name} to index in {classifier}")
        };
        log::error_exit(g, io.err, ERROR_NOFILE, &m)?;
    }
    Ok(ctab_annotation_at_index(g, io.err, ct, index).unwrap_or(0))
}

/// `gcsaSSE`: the surface's current positions looked up on each classifier's sphere. FS-2022: a
/// label's vertex the surface does not have, or one with no node in reach.
pub fn external(held: Vec<Held>) -> ExternalSse {
    ExternalSse(Box::new(move |g, io, mris: &Mris, l_external| {
        let mut sse = 0.0f64;
        let n = usize::try_from(mris.nvertices).unwrap_or(0);
        for h in &held {
            for &vno in &h.vertices {
                let Ok(v) = usize::try_from(vno) else {
                    continue;
                };
                if v >= n {
                    let what = format!("is not one of the surface's {n}");
                    return Err(outside(g, io, h, v, &what));
                }
                let p = mris.vertex(v);
                let at = [p.x, p.y, p.z];
                let (table, sphere) = (&h.gcsa.mht_priors, &h.gcsa.mris_priors);
                let (node, _) = match &h.nodes {
                    Some(pos) => table.find_closest_vertex_no_xyz_at(g, io.err, sphere, pos, at)?,
                    None => table.find_closest_vertex_no_xyz(g, io.err, sphere, at)?,
                };
                let Ok(k) = usize::try_from(node) else {
                    return Err(outside(g, io, h, v, "is far from the classifier's sphere"));
                };
                let labels = &h.gcsa.cp_labels[h.gcsa.cp_first[k]..h.gcsa.cp_first[k + 1]];
                if !labels.contains(&h.annot) {
                    sse += f64::from(l_external);
                }
            }
        }
        Ok(sse)
    }))
}

/// FS-2022: FreeSurfer reads outside its tables; an error that names the vertex by default.
fn outside(g: &mut Globals, io: &mut Io, h: &Held, v: usize, what: &str) -> Fatal {
    let text = format!("{NAME} -L {}: the label's vertex {v} {what}", h.label);
    g.notices.add(&FS_2022, text.clone());
    if g.notices.reproduce() {
        return Fatal::Exit(SEGFAULT);
    }
    match log::error_exit(g, io.err, ERROR_BADPARM, &text) {
        Err(f) => f,
        Ok(_) => Fatal::Exit(1),
    }
}
