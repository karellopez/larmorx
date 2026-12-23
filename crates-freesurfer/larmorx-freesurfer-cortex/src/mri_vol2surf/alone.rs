// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The options of `mri_vol2surf` that are programs of their own and end the run where they are read:
//! `--v2slabel` (a segmentation's labels at the vertices, looked for along the normals), `--profile`
//! (a volume along the normals), `--vol2surf` (the sampling without a subject's folder),
//! `--norm-pointset` (a normal as a point set), `--closest-vertex`.

use std::io::Write;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_1986, FS_1988, FS_1989, FS_1994};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::Matrix;
use larmorx_freesurfer_core::utils::resolve;
use larmorx_freesurfer_gca::transform::GcaLtaIo;
use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};

use larmorx_freesurfer_mri::ctab::ctab_deep_copy;
use larmorx_freesurfer_mri::lta::{Lta, REGISTER_DAT};
use larmorx_freesurfer_mri::mri::{
    MGZ_INTENT_UNKNOWN, MRI_FLOAT, MRI_INT, MRI_UCHAR, Mri, SAMPLE_CUBIC, SAMPLE_NEAREST,
    mri_alloc_from_vol_geom, mri_alloc_sequence, mri_copy_header, mri_copy_pulse_parameters,
    mri_interp_code,
};
use larmorx_freesurfer_mri::tkreg::tkreg_mtx;
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::curvfile::read_curvature_file;
use larmorx_freesurfer_surf::look::read_to_look;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::resample::store;
use larmorx_freesurfer_surf::vol2surf::{
    Along, ClosestVertex, Into, Sampler, Shift, norm2pointset, sample, sample_profile, steps,
    vsm_places,
};
use larmorx_freesurfer_volume::ltaops::{InvertInto, lta_change_type, lta_invert};
use larmorx_freesurfer_volume::ltawrite::lta_read;
use larmorx_freesurfer_volume::vgeom::vg_is_equal;

use super::main::NAME;
use super::options::Options;
use crate::cmdline::{scan_d, scan_lf};
use crate::program::{Run, missing_value};

/// One of the options with its arguments: the run's status.
pub fn run(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    option: &str,
    v: &[String],
) -> Result<i32, Fatal> {
    match option {
        "--v2slabel" => v2s_label(g, r, v),
        "--profile" => profile(g, r, v),
        "--vol2surf" => vol2surf(g, r, o, v),
        "--norm-pointset" => norm_pointset(g, r, v),
        _ => closest_vertex(g, r, v),
    }
}

/// `ERROR: <option> requires <n> args` and the usage lines, status 1.
fn requires(r: &mut Run, lines: &str) -> Result<i32, Fatal> {
    let _ = r.out.write_all(lines.as_bytes());
    Ok(1)
}

fn volume(g: &mut Globals, r: &mut Run, name: &str) -> Result<Mri, Fatal> {
    mri_read_volume(g, r.out, r.err, r.env, r.dir, name)?.ok_or(Fatal::Exit(1))
}

fn surface(g: &mut Globals, r: &mut Run, name: &str) -> Result<Mris, Fatal> {
    let dir = r.dir;
    read_to_look(g, &mut SurfGlobals::default(), &mut r.io(), dir, name, true)?
        .ok_or(Fatal::Exit(1))
}

fn lta(g: &mut Globals, r: &mut Run, name: &str) -> Result<Lta, Fatal> {
    let mut io = GcaLtaIo { env: r.env };
    lta_read(g, r.out, r.err, r.dir, name, &mut io)?.ok_or(Fatal::Exit(1))
}

/// `MRIwrite(m, name)`: its status.
fn write(g: &mut Globals, r: &mut Run, m: &mut Mri, name: &str) -> Result<i32, Fatal> {
    mri_write(
        g,
        r.out,
        r.err,
        r.env,
        r.dir,
        m,
        name,
        None,
        MGZ_INTENT_UNKNOWN,
    )
}

fn number(g: &mut Globals, s: &str, or: f64) -> f64 {
    scan_lf(g, s).unwrap_or(or)
}

/// The steps from `start` to `end`, FS-1994: none ends FreeSurfer (`dstep` 0 or below: without end).
fn stepped(g: &mut Globals, r: &mut Run, what: &str, start: f64, step: f64) -> Result<(), Fatal> {
    if step.is_nan() || start + step > start {
        return Ok(());
    }
    g.notices.add(
        &FS_1994,
        format!("{NAME} {what}: a step of {step}: FreeSurfer never ends"),
    );
    let _ = writeln!(
        r.err,
        "{NAME}: {what}: the step must be above 0, not {}",
        cfmt::g(step, 6)
    );
    Err(Fatal::Exit(1))
}

/// `--v2slabel <seg> <surf> <inward> <outward> <step> <map|ignore> <output> <profile|ignore>`: each
/// vertex's label, the first above 0 outwards from it, else inwards (`V2SLabel`).
fn v2s_label(g: &mut Globals, r: &mut Run, v: &[String]) -> Result<i32, Fatal> {
    let what = "--v2slabel";
    if v.len() < 8 && !g.notices.reproduce() {
        g.notices.add(
            &FS_1986,
            format!("{NAME}: option '{what}' without its eight values: FreeSurfer reads a NULL argument and crashes (status 139)"),
        );
        let _ = writeln!(r.err, "{NAME}: option {what} needs 8 values");
        return Ok(1);
    }
    // (FreeSurfer crashes at the first argument that is not there)
    macro_rules! arg {
        ($k:expr) => {
            match v.get($k) {
                Some(s) => s.as_str(),
                None => return Err(missing_value(g, r, &FS_1986, NAME, what, "8 values")),
            }
        };
    }
    let seg = volume(g, r, arg!(0))?;
    let surf = surface(g, r, arg!(1))?;
    let inward = number(g, arg!(2), 0.5);
    let outward = number(g, arg!(3), 1.0);
    let delta = number(g, arg!(4), 0.1);
    let map = match arg!(5) {
        "ignore" => None,
        name => Some(volume(g, r, name)?),
    };
    if -inward <= outward {
        stepped(g, r, what, -inward, delta)?;
    }
    let range = (-inward, outward, delta);
    let mut prof = sample_profile(
        g,
        &mut r.io(),
        &surf,
        &seg,
        range,
        -1.0,
        SAMPLE_NEAREST,
        map.as_ref(),
    )?;
    if let Some(ct) = &seg.ct {
        prof.ct = ctab_deep_copy(g, r.err, Some(ct));
    }
    let (mut nearest, mut at) = (10e10f64, 0usize);
    for (n, d) in steps(range.0, range.1, range.2).into_iter().enumerate() {
        if nearest > d.abs() {
            nearest = d.abs();
            at = n;
        }
        let _ = writeln!(
            r.out,
            "n={n} d={} dmin={} nd0={at}",
            cfmt::g(d, 6),
            cfmt::g(nearest, 6)
        );
    }
    let mut out = mri_alloc_sequence(g, r.out, r.err, surf.nvertices, 1, 1, MRI_INT, 1)?;
    mri_copy_header(g, r.out, r.err, &seg, Some(&mut out))?;
    if let Some(ct) = &seg.ct {
        out.ct = ctab_deep_copy(g, r.err, Some(ct));
    }
    mri_copy_pulse_parameters(&seg, &mut out);
    let mut found = 0;
    for vno in 0..surf.nvertices {
        let outwards = at as i32..prof.nframes;
        let inwards = (1..=at as i32).rev();
        for f in outwards.chain(inwards) {
            let id = mri_get_vox_val(g, r.err, &prof, vno, 0, 0, f, 0)? as i32;
            if id > 0 {
                mri_set_vox_val(g, r.err, &mut out, vno, 0, 0, 0, id as f32, 0)?;
                found += 1;
                break;
            }
        }
    }
    let _ = writeln!(r.out, "nfound tot {found}, nd0 = {at}");
    if write(g, r, &mut out, arg!(6))? != 0 {
        return Ok(1);
    }
    match arg!(7) {
        "ignore" => {}
        name => {
            if write(g, r, &mut prof, name)? != 0 {
                return Ok(1);
            }
        }
    }
    Ok(0)
}

/// `--profile <surf> <vol> <dist> <delta> <sigma> <interp> <output>`.
fn profile(g: &mut Globals, r: &mut Run, v: &[String]) -> Result<i32, Fatal> {
    if v.len() < 7 {
        return requires(
            r,
            "ERROR: --profile requires 7 args\nUSAGE: --profile surf vol dist delta sigma interp output\n",
        );
    }
    let surf = surface(g, r, &v[0])?;
    let vol = volume(g, r, &v[1])?;
    let dist = number(g, &v[2], 0.0);
    let mut delta = number(g, &v[3], 0.0);
    let sigma = number(g, &v[4], 0.0);
    let mut interp = mri_interp_code(&v[5]);
    if interp < 0 {
        let _ = writeln!(
            r.out,
            "Interp string {} not recog, use nearest, trilinear, tli, sinc, or cubic0",
            v[5]
        );
        return Ok(1);
    }
    if v[5] == "cubic" {
        interp = SAMPLE_CUBIC;
    }
    if delta <= 0.0 {
        delta = f64::from(vol.xsize) / 2.0;
    }
    let six = |x: f64| cfmt::g(x, 6);
    let _ = writeln!(
        r.out,
        "dist {}, delta={}, sigma={}, interp {} {interp}",
        six(dist),
        six(delta),
        six(sigma),
        v[5]
    );
    let range = (-dist, dist, delta);
    if -dist <= dist {
        stepped(g, r, "--profile", -dist, delta)?;
    }
    let mut out = sample_profile(g, &mut r.io(), &surf, &vol, range, sigma, interp, None)?;
    out.tr = delta as f32;
    let err = write(g, r, &mut out, &v[6])?;
    if err != 0 {
        return Ok(err);
    }
    let _ = write!(
        r.out,
        "freeview -f {}:overlay={}\nmri_vol2surf --profile done\n",
        v[0], v[6]
    );
    Ok(0)
}

const VOL2SURF_USAGE: &str = "ERROR: --vol2surf requires 9 args
USAGE: --vol2surf vol surf projtype projdist projmap reg vsm interp output
 projtype 0=absdist, 1=frac (if 0, projmap arg will be ignored)
 projmap : map to get the values for projection (usually thickness)
 reg : LTA registration file (or 'regheader', surf must have vol geom) \n   LTA files can go in either direction if surf has a valid vol geom
 vsm : voxel shift map for B0 correction (or 'novsm')
 interp 0=nearest, 1=trilin, 5=cubicbspline
 To include a vsmlta, spec --vsm-reg before --vol2surf";

/// `--vol2surf <vol> <surf> <projtype> <projdist> <projmap> <reg|regheader> <vsm|novsm> <interp>
/// <output>`.
fn vol2surf(g: &mut Globals, r: &mut Run, o: &Options, v: &[String]) -> Result<i32, Fatal> {
    if v.len() < 9 {
        return requires(r, VOL2SURF_USAGE);
    }
    let vol = volume(g, r, &v[0])?;
    let mut surf = surface(g, r, &v[1])?;
    let kind = scan_d(g, &v[2]).unwrap_or(0);
    let dist = number(g, &v[3], 0.0);
    if kind == 1 {
        let dir = r.dir;
        let mut sg = SurfGlobals::default();
        if read_curvature_file(g, &mut sg, &mut r.io(), dir, &mut surf, &v[4], None, None)? != 0 {
            return Ok(1);
        }
    }
    let reg: Option<Matrix> = if v[5] == "regheader" {
        if surf.vg.valid == 0 {
            let _ = writeln!(
                r.out,
                "ERROR: volume geometry of input surface is not valid, cannot use regheader"
            );
            return Ok(1);
        }
        let targ = mri_alloc_from_vol_geom(g, r.out, r.err, &surf.vg, MRI_UCHAR, 1, true)?;
        Some(tkreg_mtx(g, r.out, r.err, &targ.vg, &vol.vg, None)?)
    } else {
        let mut l = lta(g, r, &v[5])?;
        lta_change_type(g, r.out, r.err, r.env, &mut l, REGISTER_DAT)?;
        let mut vg = vol.vg.clone();
        vg.valid = 1;
        g.vg_is_equal_threshold = 10e-3;
        if vg_is_equal(g, &vg, &l.xforms[0].src) == 0 {
            if vg_is_equal(g, &vg, &l.xforms[0].dst) == 0 {
                let _ = writeln!(
                    r.out,
                    "ERRRO: input volume VG does not match LTA source or target VG"
                );
                return Ok(1);
            }
            let _ = writeln!(
                r.out,
                "INFO: input volume VG matches LTA target VG, inverting "
            );
            if let Some(i) = lta_invert(g, r.out, r.err, InvertInto::New(&l))?.into_new() {
                l = i;
            }
        }
        l.xforms.into_iter().next().and_then(|x| x.m_l)
    };
    let vsm = match v[6].as_str() {
        "novsm" => None,
        name => Some(volume(g, r, name)?),
    };
    let interp = scan_d(g, &v[7]).unwrap_or(0);
    let _ = writeln!(
        r.out,
        "projtype {kind}, projdist {}, interp {interp}",
        cfmt::g(dist, 6)
    );
    let along = if kind == 0 {
        Along::Distance(dist as f32)
    } else {
        Along::Thickness(dist as f32)
    };
    let shift = vsm.as_ref().map(|map| Shift {
        map,
        lta: o.vsm_lta.as_ref(),
        pedir: o.pedir,
    });
    let places = vsm_places(
        g,
        &mut r.io(),
        &vol,
        reg.as_ref(),
        &surf,
        along,
        shift.as_ref(),
    )?;
    let Some(places) = places else {
        return Ok(1);
    };
    let mut vals = vec![0f32; places.len() * vol.nframes.max(0) as usize];
    sample(
        g,
        &mut r.io(),
        &vol,
        &places,
        interp,
        Sampler::Vsm,
        Into::First,
        &mut vals,
    )?;
    let mut out = mri_alloc_sequence(
        g,
        r.out,
        r.err,
        surf.nvertices,
        1,
        1,
        MRI_FLOAT,
        vol.nframes,
    )?;
    mri_copy_header(g, r.out, r.err, &vol, Some(&mut out))?;
    (out.vg.xsize, out.vg.ysize, out.vg.zsize) = (1.0, 1.0, 1.0);
    store(&mut out, &vals);
    let err = write(g, r, &mut out, &v[8])?;
    let _ = writeln!(r.out, "mri_vol2surf --volsurf done");
    Ok(err)
}

/// `--norm-pointset <surf> <vertex> <dist> <delta> <output>`.
fn norm_pointset(g: &mut Globals, r: &mut Run, v: &[String]) -> Result<i32, Fatal> {
    if v.len() < 5 {
        return requires(
            r,
            "ERROR: --norm-pointset requires 5 args\nUSAGE: --norm-pointset surf vtxno dist delta output\n",
        );
    }
    let surf = surface(g, r, &v[0])?;
    let vno = scan_d(g, &v[1]).unwrap_or(0);
    let dist = number(g, &v[2], 0.0);
    let delta = number(g, &v[3], 0.0);
    let path = resolve(r.dir, &v[4]);
    if std::fs::write(&path, b"").is_err() {
        let _ = writeln!(r.out, "ERROR: opening {} for writing", v[4]);
        return Ok(1);
    }
    let _ = writeln!(
        r.out,
        "vtxno = {vno}, dist {}, delta={}",
        cfmt::g(dist, 6),
        cfmt::g(delta, 6)
    );
    if !(0..surf.nvertices).contains(&vno) {
        g.notices.add(
            &FS_1989,
            format!("{NAME} --norm-pointset: vertex {vno} of a surface of {} vertices: FreeSurfer reads memory it does not own", surf.nvertices),
        );
        let _ = writeln!(
            r.err,
            "{NAME}: --norm-pointset: vertex {vno} is not one of the surface's {} vertices",
            surf.nvertices
        );
        return Ok(1);
    }
    if -dist <= dist {
        stepped(g, r, "--norm-pointset", -dist, delta)?;
    }
    let text = norm2pointset(r.out, &surf, vno as usize, (-dist, dist, delta));
    let _ = std::fs::write(&path, text);
    let _ = writeln!(r.out, "mri_vol2surf --norm-pointset done");
    Ok(0)
}

/// `--closest-vertex <x> <y> <z> <1|2> <lta|nofile> <surf> <output|nofile>`.
fn closest_vertex(g: &mut Globals, r: &mut Run, v: &[String]) -> Result<i32, Fatal> {
    if v.len() < 7 {
        let n = v.len();
        return requires(
            r,
            &format!(
                "ERROR: --closest-vertex requires  7 args ({n})\nUSAGE: --closest-vertex x y z coords ltafile surf outfile\n  coords: 1=scanner,2=tkreg, ltafile=nofile for not using lta, outfile can be nofile too\n"
            ),
        );
    }
    let p: [f64; 3] = std::array::from_fn(|k| number(g, &v[k], 0.0));
    let space = scan_d(g, &v[3]).unwrap_or(0);
    let mut cv = ClosestVertex::default();
    if v[4] != "nofile" {
        cv.lta = Some(lta(g, r, &v[4])?);
    }
    let surf = surface(g, r, &v[5])?;
    if !cv.init(g, &mut r.io(), &surf)? {
        g.notices.add(
            &FS_1988,
            if g.notices.reproduce() {
                format!("{NAME} --closest-vertex: the transform is not the surface's: the point taken as it is, as in FreeSurfer")
            } else {
                format!("{NAME} --closest-vertex: the transform is not the surface's: an error (FreeSurfer takes the point as it is)")
            },
        );
        if !g.notices.reproduce() {
            return Ok(1);
        }
    }
    cv.print(g, &mut r.io())?;
    let m = match space {
        1 => cv.scanner2tkreg.as_ref(),
        2 => cv.tkreg2tkreg.as_ref(),
        _ => {
            let _ = writeln!(r.out, "ERROR: coordtype = {space}, must be 1 or 2");
            return Ok(1);
        }
    };
    let (vno, dist) = ClosestVertex::closest(g, &mut r.io(), &surf, p, m)?;
    let at = match usize::try_from(vno) {
        Ok(k) if k < surf.nvertices as usize => {
            let x = surf.vertex(k);
            [x.x, x.y, x.z].map(f64::from)
        }
        _ => [0.0; 3],
    };
    let four = |x: f64| format!("{:>8}", cfmt::f(x, 4));
    let line = format!(
        "{vno:8}  {}  {} {} {}\n",
        four(dist),
        four(at[0]),
        four(at[1]),
        four(at[2])
    );
    let _ = r.out.write_all(line.as_bytes());
    let _ = r.out.flush();
    if v[6] != "nofile" && std::fs::write(resolve(r.dir, &v[6]), &line).is_err() {
        let _ = writeln!(r.out, "ERROR: could not open {} for writing", v[6]);
        return Ok(1);
    }
    Ok(0)
}
