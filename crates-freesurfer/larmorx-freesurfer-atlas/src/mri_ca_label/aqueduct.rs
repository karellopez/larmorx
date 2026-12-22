// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The cerebral aqueduct (`-sa-aqueduct`): `MRIaqueductSeg` (`utils/cma.cpp` 2160-2389 of
//! FreeSurfer 8.2.0; queue item 3.6-08, track A's relay 80).
//!
//! The mean of the image in the brain stem, which the last step's threshold uses, is 0: the line
//! that adds it up is commented out in FreeSurfer's source (`t1bmn = 0` is printed). A voxel is then
//! dark enough below a tenth of the aqueduct's mean only. Kept (rule C: the authors describe the
//! results of this form as good).

use larmorx_core::defects::{FS_1438, FS_1439};
use larmorx_freesurfer_core::affine::float_to_int;
use larmorx_freesurfer_core::cstd::format_double;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_filter::volcluster::clust_get_clusters;
use larmorx_freesurfer_gca::gcalabel::{Extent, Io};
use larmorx_freesurfer_io::colortab::ctab_read_default;
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::ctab::ColorTableEntry;
use larmorx_freesurfer_mri::mri::{MRI_INT, MRI_UCHAR, Mri, SAMPLE_NEAREST, mri_alloc};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::cma::{Brain_Stem, Fourth_Ventricle, Third_Ventricle};
use larmorx_freesurfer_volume::combine::mri_dim_mismatch;
use larmorx_freesurfer_volume::coords::dircos_to_orientation_string;
use larmorx_freesurfer_volume::orient::orientation_string_to_dircos;
use larmorx_freesurfer_volume::resample::mri_resample;
use larmorx_freesurfer_volume::resize::mri_seq_change_type;

/// The aqueduct's label in FreeSurfer's colour table.
const AQUEDUCT: i32 = 540;

/// `%g` of a number.
fn g6(x: f64) -> String {
    format_double("%g", x).unwrap_or_default()
}

fn crash<T>(m: Option<T>) -> Result<T, Fatal> {
    m.ok_or(Fatal::Exit(139))
}

/// `MRIaqueductSeg(aseg, t1, t1thresh)`: a copy of the labels with the cerebral aqueduct (540):
/// `None` after `ERROR: MRIaqueductSeg(): dimension mismatch` when the volumes' sizes differ.
///
/// In left-to-right, posterior-to-anterior, inferior-to-superior order (the volumes turned to it
/// and back, nearest voxel): from the highest slice of the fourth ventricle down, the voxels of the
/// ventricle or the brain stem in a slice's islands that are not brain stem, but its first one, are
/// aqueduct; above the first slice with such an island the whole ventricle is; the first slice
/// without one after it ends the search. Then the brain stem voxels on the line from the aqueduct
/// to the nearest voxel of the third ventricle, and their dark face neighbours in the slice.
pub fn mri_aqueduct_seg(
    io: &mut Io,
    env: &Environment,
    dir: Option<&std::path::Path>,
    aseg_a: &Mri,
    t1_a: &Mri,
    t1thresh: f64,
) -> Result<Option<Mri>, Fatal> {
    if mri_dim_mismatch(aseg_a, t1_a, false) != 0 {
        let _ = writeln!(io.out, "ERROR: MRIaqueductSeg(): dimension mismatch");
        return Ok(None);
    }
    let mut aseg = crash(mri_copy(io.g, io.out, io.err, aseg_a, None)?.into_new())?;
    let mut t1 = crash(mri_copy(io.g, io.out, io.err, t1_a, None)?.into_new())?;
    if aseg.mtype == MRI_UCHAR {
        let _ = writeln!(io.out, "Changing aseg type from uchar to int");
        aseg = crash(mri_seq_change_type(
            io.g, io.out, io.err, env, &mut aseg, MRI_INT, 0.0, 0.999, 1,
        )?)?;
    }
    let ostr = dircos_to_orientation_string(&aseg.vg).1;
    let ras = ostr == *b"RAS";
    let name = String::from_utf8_lossy(&ostr).into_owned();
    let _ = writeln!(io.out, "Orientation {name}");
    if !ras {
        let _ = writeln!(io.out, "Reorientating to RAS");
        let mut template = crash(mri_copy(io.g, io.out, io.err, &aseg, None)?.into_new())?;
        orientation_string_to_dircos(io.g, io.out, &mut template, b"RAS");
        let near = SAMPLE_NEAREST;
        aseg = crash(mri_resample(io.g, io.out, io.err, &aseg, &template, near)?)?;
        t1 = crash(mri_resample(io.g, io.out, io.err, &t1, &template, near)?)?;
    }
    let e = Extent::of(&aseg);
    let label = |io: &mut Io, m: &Mri, c: i32, r: i32, s: i32| -> Result<i32, Fatal> {
        let f = mri_get_vox_val(io.g, io.err, m, c, r, s, 0, 0)?;
        Ok(float_to_int(io.g, f64::from(f), "MRIaqueductSeg"))
    };
    let mut v3: Vec<[i32; 3]> = Vec::new();
    let (mut ap, mut si) = ((e.h, 0), (e.d, 0));
    let (mut nv4, mut nbs) = (0, 0);
    for c in 0..e.w {
        for r in 0..e.h {
            for s in 0..e.d {
                match label(io, &aseg, c, r, s)? {
                    l if l == Third_Ventricle => v3.push([c, r, s]),
                    l if l == Brain_Stem => nbs += 1,
                    l if l == Fourth_Ventricle => {
                        nv4 += 1;
                        ap = (ap.0.min(r), ap.1.max(r));
                        si = (si.0.min(s), si.1.max(s));
                    }
                    _ => {}
                }
            }
        }
    }
    let _ = writeln!(
        io.out,
        "nv4 = {nv4}, AP=({},{}) SI=({},{})\nnv3 {}",
        ap.0,
        ap.1,
        si.0,
        si.1,
        v3.len()
    );
    let t1bs = sse::div64(0.0, f64::from(nbs));
    let _ = writeln!(io.out, "nbs0 = {nbs}, t1bmn = {}", g6(t1bs));

    let mut total = 0i32;
    let mut found = false;
    let mut aq: Vec<[i32; 3]> = Vec::new();
    let mut sum = 0.0f64;
    let mut take = |io: &mut Io, aseg: &mut Mri, p: [i32; 3]| -> Result<(), Fatal> {
        let [c, r, s] = p;
        mri_set_vox_val(io.g, io.err, aseg, c, r, s, 0, AQUEDUCT as f32, 0)?;
        aq.push(p);
        let v = mri_get_vox_val(io.g, io.err, &t1, c, r, s, 0, 0)?;
        sum = sse::add64(sum, f64::from(v));
        Ok(())
    };
    for s in (si.0..=si.1).rev() {
        let mut slice = mri_alloc(io.g, io.out, io.err, e.w, e.h, 1, MRI_INT)?;
        let mut nnotbs = 0;
        for c in 0..e.w {
            for r in 0..e.h {
                let on = label(io, &aseg, c, r, s)? != Brain_Stem;
                nnotbs += i32::from(on);
                let v = f32::from(u8::from(on));
                mri_set_vox_val(io.g, io.err, &mut slice, c, r, 0, 0, v, 0)?;
            }
        }
        let list = clust_get_clusters(
            io.g, io.out, io.err, &slice, 0, 0.5, 0.0, 0, 0.0, None, None, false,
        )?;
        for vc in list.iter().skip(1) {
            for (&c, &r) in vc.col.iter().zip(&vc.row) {
                let l = label(io, &aseg, c, r, s)?;
                if l != Fourth_Ventricle && l != Brain_Stem {
                    continue;
                }
                take(io, &mut aseg, [c, r, s])?;
                found = true;
                total += 1;
            }
        }
        let mut nv4 = 0;
        if !found {
            for c in 0..e.w {
                for r in 0..e.h {
                    if label(io, &aseg, c, r, s)? != Fourth_Ventricle {
                        continue;
                    }
                    take(io, &mut aseg, [c, r, s])?;
                    nv4 += 1;
                    total += 1;
                }
            }
        }
        let _ = writeln!(
            io.out,
            "s={s} nnotbs={nnotbs} nc={} aqfound={} nv4r={nv4} naqtot={total}",
            list.len(),
            i32::from(found)
        );
        if found && list.len() <= 1 {
            break;
        }
    }
    let t1aq = sse::div64(sum, f64::from(total));
    if aq.is_empty() || v3.is_empty() {
        // no pair of voxels to join: FreeSurfer reads before its lists
        io.g.notices.add(
            &FS_1438,
            format!(
                "MRIaqueductSeg: {} aqueduct voxels and {} of the third ventricle",
                aq.len(),
                v3.len()
            ),
        );
        if io.g.notices.reproduce() {
            return Err(Fatal::Exit(139));
        }
    } else {
        join(
            io,
            &mut aseg,
            &t1,
            [&aq, &v3],
            [t1bs, t1aq, t1thresh],
            &mut total,
        )?;
    }
    if !ras {
        let _ = writeln!(io.out, "Reorientating back to {name}");
        aseg = crash(mri_resample(
            io.g,
            io.out,
            io.err,
            &aseg,
            aseg_a,
            SAMPLE_NEAREST,
        )?)?;
    }
    if aseg.ct.is_none() {
        aseg.ct = ctab_read_default(io.g, env, io.out, io.err, dir);
    }
    let ct = crash(aseg.ct.as_mut())?;
    let k = AQUEDUCT as usize;
    if ct.entries.len() <= k {
        io.g.notices.add(
            &FS_1439,
            format!(
                "MRIaqueductSeg: a colour table of {} entries (the aqueduct is {AQUEDUCT})",
                ct.entries.len()
            ),
        );
        ct.entries.resize(k + 1, None);
    }
    let cte = ct.entries[k].get_or_insert_with(|| Box::new(ColorTableEntry::default()));
    cte.name = b"Cerebral-Aqueduct".to_vec();
    (cte.ri, cte.gi, cte.bi, cte.ai) = (170, 85, 255, 0);
    let f = |x: f64| sse::div64(x, 255.0) as f32;
    (cte.rf, cte.gf, cte.bf) = (f(170.0), f(85.0), f(255.0));
    let vol = sse::mul(
        sse::mul(sse::mul(total as f32, aseg.vg.xsize), aseg.vg.ysize),
        aseg.vg.zsize,
    );
    let _ = writeln!(
        io.out,
        "#AQ# Found {total} aqueduct voxels = {} mm3 thresh = {}",
        g6(f64::from(vol)),
        g6(t1thresh)
    );
    Ok(Some(aseg))
}

/// The line from the aqueduct's voxel to the third ventricle's nearest to each other (the first of
/// equal pairs), in 100 steps: each brain stem voxel on it becomes aqueduct, and its face
/// neighbours in the slice that are brain stem and not above the threshold.
fn join(
    io: &mut Io,
    aseg: &mut Mri,
    t1: &Mri,
    [aq, v3]: [&[[i32; 3]]; 2],
    [t1bs, t1aq, t1thresh]: [f64; 3],
    total: &mut i32,
) -> Result<(), Fatal> {
    let (mut best, mut n, mut m) = (i64::MAX, aq[0], v3[0]);
    for a in aq {
        for b in v3 {
            let d: i64 = a
                .iter()
                .zip(b)
                .map(|(&i, &j)| i64::from(i - j) * i64::from(i - j))
                .sum();
            if d < best {
                (best, n, m) = (d, *a, *b);
            }
        }
    }
    let dmin = sse::sqrt64(best as f64);
    let step = |k: usize| sse::div64(f64::from(m[k] - n[k]), dmin);
    let [dc, dr, ds] = [step(0), step(1), step(2)];
    let _ = writeln!(
        io.out,
        "Aq-V3: {}  ({},{},{})  ({},{},{}) ({},{},{}) t1aqmn={} ",
        g6(dmin),
        n[0],
        n[1],
        n[2],
        m[0],
        m[1],
        m[2],
        g6(dc),
        g6(dr),
        g6(ds),
        g6(t1aq)
    );
    let thresh = sse::add64(sse::mul64(sse::sub64(t1bs, t1aq), t1thresh), t1aq);
    let mut nrecode = 0;
    let mut d = 0.0f64;
    while d < dmin {
        let at = |k: usize, x: f64| sse::add64(f64::from(n[k]), sse::mul64(x, d)).round() as i32;
        let [c, r, s] = [at(0, dc), at(1, dr), at(2, ds)];
        d = sse::add64(d, sse::div64(dmin, 100.0));
        let stem = |io: &mut Io, aseg: &Mri, c: i32, r: i32| -> Result<bool, Fatal> {
            let f = mri_get_vox_val(io.g, io.err, aseg, c, r, s, 0, 0)?;
            Ok(float_to_int(io.g, f64::from(f), "MRIaqueductSeg") == Brain_Stem)
        };
        if !stem(io, aseg, c, r)? {
            continue;
        }
        mri_set_vox_val(io.g, io.err, aseg, c, r, s, 0, AQUEDUCT as f32, 0)?;
        *total += 1;
        for (ac, ar) in [(-1, 0), (0, -1), (0, 0), (0, 1), (1, 0)] {
            let (c1, r1) = (c + ac, r + ar);
            let on = stem(io, aseg, c1, r1)?;
            let v = f64::from(mri_get_vox_val(io.g, io.err, t1, c1, r1, s, 0, 0)?);
            if !on || v > thresh {
                continue;
            }
            mri_set_vox_val(io.g, io.err, aseg, c1, r1, s, 0, AQUEDUCT as f32, 0)?;
            *total += 1;
            nrecode += 1;
            let _ = writeln!(
                io.out,
                "recode {nrecode} {Brain_Stem} {} {} {} {}",
                g6(v),
                g6(t1bs),
                g6(t1aq),
                g6(thresh)
            );
        }
    }
    Ok(())
}
