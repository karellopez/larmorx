// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A surface's overlays read and written together (`MRISurfOverlay`, `utils/MRISurfOverlay.cpp`; relay 3
//! of track F, for `mris_convert -c`, `--mergegifti` and `--splitgifti`).

use std::path::Path;

use larmorx_core::defects::FS_2145;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_NOFILE, Fatal, NO_ERROR};
use larmorx_freesurfer_io::gifti_common::NIFTI_INTENT_SHAPE;
use larmorx_freesurfer_io::identify::{
    ASCII_FILE, GIFTI_FILE, MRI_CURV_FILE, MRI_MGH_FILE, MRI_VOLUME_TYPE_UNKNOWN, NII_FILE,
    VTK_FILE, mri_identify,
};
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, mri_alloc};
use larmorx_io::gifti::intent_to_string;

use crate::aaa::SurfGlobals;
use crate::coords::Io;
use crate::curvfile::{read_curvature_file, write_curvature};
use crate::gifti::{
    FS_MRISURFOVERLAY_SHAPE, FS_MRISURFOVERLAY_STATS, GiftiRead, OverlayInfo, mris_read_gifti_file,
};
use crate::gifti_write::{
    get_gifti_intent, mris_write_gifti_combined, mris_write_gifti_mri,
    mris_write_gifti_stats_overlay,
};
use crate::mris::Mris;
use crate::names::{MRIS_ASCII_FILE, mris_file_name_type};

/// `MRISurfOverlay::getFileFormat(name)`: the type `mri_identify` gives, `ASCII_FILE` for an ASCII
/// surface's name, unknown (-1) for a type no overlay has.
pub fn file_format(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&Path>,
    name: &str,
) -> Result<i32, Fatal> {
    let mut t = mri_identify(g, dir, io.env, io.out, io.err, name)?;
    if mris_file_name_type(g, name) == MRIS_ASCII_FILE {
        t = ASCII_FILE;
    }
    let known = [
        MRI_CURV_FILE,
        MRI_MGH_FILE,
        NII_FILE,
        GIFTI_FILE,
        ASCII_FILE,
        VTK_FILE,
    ];
    Ok(if known.contains(&t) {
        t
    } else {
        MRI_VOLUME_TYPE_UNKNOWN
    })
}

/// A shape's `ShapeDataType`, from what its file's name holds.
fn shape_type(name: &str) -> &'static [u8] {
    [
        (".thickness", "Thickness"),
        (".curv", "CurvatureRadial"),
        (".sulc", "SulcalDepth"),
        (".area", "Area"),
        (".volume", "Volume"),
        (".jacobian", "Jacobian"),
    ]
    .iter()
    .find(|(part, _)| name.contains(part))
    .map_or(b"", |(_, t)| t.as_bytes())
}

/// What `MRISurfOverlay::read` gives: the overlays and, for each file, whether it was read
/// (FreeSurfer drops that answer).
pub struct Overlays {
    pub info: Vec<OverlayInfo>,
    /// The files that were not read.
    pub unread: Vec<String>,
}

/// `MRISurfOverlay::read(TRUE, mris, mergegifti)`: each file read as a curvature of the surface
/// (`MRISreadCurvatureFile`), with `merge` each into a volume of its own (a GIFTI file's arrays
/// each as one).
pub fn read(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    files: &[String],
    merge: bool,
) -> Result<Overlays, Fatal> {
    let mut all = Overlays {
        info: Vec::new(),
        unread: Vec::new(),
    };
    for name in files {
        let format = file_format(g, io, dir, name)?;
        let mut info = OverlayInfo {
            foverlay: Some(name.as_bytes().to_vec()),
            otype: FS_MRISURFOVERLAY_SHAPE,
            gifti_intent: NIFTI_INTENT_SHAPE,
            shapedatatype: shape_type(name).to_vec(),
            format,
            overlaymri: None,
            n_vals_per_vertex: 1,
        };
        let status = if !merge {
            // (`overlayInfo.__format` looked for again when it is unknown)
            if format == MRI_VOLUME_TYPE_UNKNOWN {
                info.format = file_format(g, io, dir, name)?;
            }
            let s = read_curvature_file(g, sg, io, dir, mris, name, None, None)?;
            all.info.push(info);
            s
        } else if format == GIFTI_FILE {
            read_curvature_file(g, sg, io, dir, mris, name, None, Some(&mut all.info))?
        } else {
            if format == MRI_VOLUME_TYPE_UNKNOWN {
                info.format = file_format(g, io, dir, name)?;
            }
            let mut m = mri_alloc(g, io.out, io.err, mris.nvertices, 1, 1, MRI_FLOAT)?;
            let s = read_curvature_file(g, sg, io, dir, mris, name, Some(&mut m), None)?;
            info.overlaymri = Some(m);
            all.info.push(info);
            s
        };
        if status != NO_ERROR {
            all.unread.push(name.clone());
        }
    }
    Ok(all)
}

/// `MRISurfOverlay::write(mris, fout, mergegifti)`: the overlays in one GIFTI file (`merge`,
/// `MRISwriteGIFTICombined`), or the surface's curvature under the first overlay's name
/// (`MRISwriteCurvature`); the writer's status.
pub fn write(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    all: &Overlays,
    fout: &str,
    merge: bool,
) -> Result<i32, Fatal> {
    if !merge && all.info.len() > 1 {
        let m = "MRISurfOverlay::write() - more than one overlay to output";
        log::error_printf(g, io.err, ERROR_NOFILE, m);
        return Ok(ERROR_NOFILE);
    }
    file_format(g, io, dir, fout)?;
    if merge {
        return mris_write_gifti_combined(g, io, dir, mris, &all.info, fout);
    }
    let name = all
        .info
        .first()
        .and_then(|i| i.foverlay.as_deref())
        .map(|b| String::from_utf8_lossy(b).into_owned());
    write_curvature(g, io, dir, mris, fout, name.as_deref())
}

/// `MRISurfOverlay::readGIFTICombined(fgifti, NULL)`: a GIFTI file's surface and overlays; `None`
/// when it holds no surface that can be read.
pub fn read_combined(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    fgifti: &str,
) -> Result<Option<(Mris, Vec<OverlayInfo>)>, Fatal> {
    let mut info = Vec::new();
    let r = mris_read_gifti_file(g, sg, io, dir, fgifti, None, Some(&mut info), -1, None)?;
    Ok(match r {
        GiftiRead::New(m) => Some((*m, info)),
        _ => None,
    })
}

/// `both.ttest`, `both.ttest-2`, ...: the file a statistics overlay comes from, what it is, and how many
/// of the kind there have been.
fn stats_name(i: &OverlayInfo, again: usize) -> String {
    let file = String::from_utf8_lossy(i.foverlay.as_deref().unwrap_or_default()).into_owned();
    let file = Path::new(&file).file_name().unwrap_or_default();
    let file = file.to_string_lossy();
    let file = file.strip_suffix(".gii").unwrap_or(&file);
    let kind = intent_to_string(i.gifti_intent);
    let kind = kind.strip_prefix("NIFTI_INTENT_").unwrap_or(kind);
    let kind = kind.to_ascii_lowercase().replace(' ', "_");
    if again > 1 {
        format!("{file}.{kind}-{again}")
    } else {
        format!("{file}.{kind}")
    }
}

/// `MRISurfOverlay::separateGIFTIDataArray(mris, outdir)`: each overlay into a GIFTI file of its own,
/// `<outdir>/<its name>.gii`, or `<outdir>/intent-dataarray-<n>.gii` without a name; the first
/// failing writer's status, and the overlay's file. A statistics overlay has the input's whole name for
/// its own in FreeSurfer, and no values; by default the input's last name, its kind and a number where
/// the kind comes again, with its values (FS-2145).
pub fn separate(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    info: &[OverlayInfo],
    outdir: &str,
) -> Result<(i32, String), Fatal> {
    let mut kinds: Vec<i32> = Vec::new();
    for (n, i) in info.iter().enumerate() {
        if i.otype == FS_MRISURFOVERLAY_STATS {
            g.notices.add(
                &FS_2145,
                "a statistics overlay of the GIFTI file in a file of its own",
            );
            if g.notices.fix() {
                kinds.push(i.gifti_intent);
                let again = kinds.iter().filter(|&&k| k == i.gifti_intent).count();
                let name = format!("{outdir}/{}.gii", stats_name(i, again));
                let status = mris_write_gifti_stats_overlay(g, io, dir, mris, i, &name)?;
                if status != NO_ERROR {
                    return Ok((status, name));
                }
                continue;
            }
        }
        let name = match &i.foverlay {
            Some(f) => format!("{outdir}/{}.gii", String::from_utf8_lossy(f)),
            None => format!("{outdir}/intent-dataarray-{n}.gii"),
        };
        let Some(m) = &i.overlaymri else { continue };
        let status = mris_write_gifti_mri(
            g,
            io,
            dir,
            mris,
            m,
            get_gifti_intent(i.otype),
            &name,
            Some(name.as_bytes()),
            Some(&i.shapedatatype),
        )?;
        if status != NO_ERROR {
            return Ok((status, name));
        }
    }
    Ok((NO_ERROR, String::new()))
}
