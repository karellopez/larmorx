// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The probe's command of relay 32 of track D: `fli`, `mrisurf_mri.cpp`'s surface-to-voxel maps
//! (`sras.rs`) and `mriflood.cpp`'s surface functions (`mriflood.rs`): one or two surfaces read by
//! `MRISread` (`d/lh.s0`, `d/lh.s1`: subdivided icosahedra moved off the centre, the second often
//! the first shrunk; open grids, srd's small meshes; now and then a face's second corner moved
//! onto its first), each with a volume geometry of the case (valid or not; LIA, RAS, LPS, a
//! permutation, an oblique rotation, now and then a singular one), `Gdiag`'s show and verbose bits
//! and `Gdiag_no` now and then, 1 to 3 volumes (`uchar` mostly; the surface's geometry, the same
//! with another extent, or their own; zeros or a pattern), then 1 to 4 operations: the four
//! conversions (`r2v`, `v2r`, `r2vc`, `v2rc`), a map made, used, loaded again for another pair and
//! used (`map`), the shell (`shl`), the ribbon (`rib`), the bounding volume (`bbv`), the interior
//! (`fil`) and the bounding volume filled (`bbf`), each printing its numbers or volume: the
//! generator and the port's answers, as `fssurfio.cpp`'s.

use super::gwr::gii_normal;
use super::mpd::{grid, ico};
use super::sfile::list_files;
use super::srd::{Mesh, be4, mesh};
use super::*;

use larmorx_freesurfer_core::histo::histo_alloc;
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, Mri, mri_alloc};
use larmorx_freesurfer_mri::vol_geom::reinit_cache;
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_surf::{
    annot, curvfile, labelsurf, mriflood, props11, readwrite, sras, valfile, vpos,
};

/// The direction cosines (`x_r x_a x_s y_r y_a y_s z_r z_a z_s`) the cases pick from.
pub(super) const FRAMES: [[f32; 9]; 6] = [
    [-1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0],
    [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
    [-1.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 1.0],
    [0.0, -1.0, 0.0, 0.0, 0.0, -1.0, 1.0, 0.0, 0.0],
    [0.6, 0.8, 0.0, -0.8, 0.6, 0.0, 0.0, 0.0, 1.0],
    [1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
];

pub(super) fn fv(t: &mut Vec<String>, x: f32) {
    t.push(format!("{:08x}", x.to_bits()));
}

/// A geometry's 15 floats: voxel sizes, direction cosines, centre.
pub(super) fn geom(t: &mut Vec<String>, g: &mut Gen, heavy: bool) -> [f32; 15] {
    let mut v = [0f32; 15];
    let size = |g: &mut Gen| {
        if heavy && g.chance(30) {
            0.0
        } else {
            g.pick(&[1.0, 1.0, 1.0, 0.5, 2.0, 1.5, 0.75])
        }
    };
    let iso = g.chance(2);
    let s0 = size(g);
    v[0] = s0;
    v[1] = if iso { s0 } else { size(g) };
    v[2] = if iso { s0 } else { size(g) };
    let fr = if g.chance(40) {
        FRAMES[5]
    } else {
        FRAMES[g.below(5) as usize]
    };
    v[3..12].copy_from_slice(&fr);
    for k in 12..15 {
        v[k] = if g.chance(3) {
            0.0
        } else {
            g.int(-64, 64) as f32 / 8.0
        };
    }
    if heavy && g.chance(30) {
        v[12 + g.below(3) as usize] = f32::from_bits(g.pick(&[0x7fc0_0000, 0x7f80_0000]));
    }
    for x in v {
        fv(t, x);
    }
    v
}

/// A surface file (binary triangle, no tags) of `m`.
fn surface_bytes(m: &Mesh) -> Vec<u8> {
    let mut b = vec![0xff, 0xff, 0xfe];
    b.extend_from_slice(b"created by me on Sun Nov 15 06:10:00 2026\n\n");
    be4(&mut b, m.v.len() as i64);
    be4(&mut b, m.f.len() as i64);
    for p in &m.v {
        for c in p {
            b.extend_from_slice(&c.to_be_bytes());
        }
    }
    for f in &m.f {
        for &x in f {
            be4(&mut b, x);
        }
    }
    b
}

pub(super) fn surface(t: &mut Vec<String>, m: &Mesh) {
    hx(t, &surface_bytes(m));
    ix(t, m.v.len() as i64);
    ix(t, m.f.len() as i64);
}

pub(super) fn fli_tokens(t: &mut Vec<String>, g: &mut Gen) {
    let heavy = g.chance(5);
    let mut m = match g.below(12) {
        0 => {
            let (w, h) = (g.int(2, 5), g.int(2, 5));
            grid(g, w, h)
        }
        1 => mesh(g, heavy),
        2 | 3 => {
            let r = g.pick(&[3.0, 4.5, 6.0]);
            ico(g, 2, r)
        }
        _ => {
            let r = g.pick(&[2.0, 3.0, 4.5, 6.0]);
            ico(g, 1, r)
        }
    };
    // srd's meshes can reach 10,000 mm: scaled into 8 mm, so a face spans few voxels (the
    // official probe's alarm is 5 seconds)
    let big =
        m.v.iter()
            .flatten()
            .fold(0f32, |a, &c| if c.abs() > a { c.abs() } else { a });
    if big.is_finite() && big > 8.0 {
        for c in m.v.iter_mut().flatten() {
            *c = *c / big * 8.0;
        }
    }
    let off: [f32; 3] = [0, 1, 2].map(|_| {
        if g.chance(2) {
            0.0
        } else {
            g.int(-12, 12) as f32 / 4.0
        }
    });
    for p in &mut m.v {
        for k in 0..3 {
            p[k] += off[k];
        }
    }
    // FS-606: a face's second corner on its first now and then
    if g.chance(8) && !m.f.is_empty() {
        let f = m.f[g.below(m.f.len() as u64) as usize];
        let p = m.v[f[0] as usize];
        m.v[f[1] as usize] = p;
    }
    let two = g.chance(2);
    ix(t, i64::from(two));
    surface(t, &m);
    if two {
        let inner = if g.chance(4) {
            match g.below(3) {
                0 => grid(g, 3, 3),
                _ => {
                    let r = g.pick(&[2.0, 3.0]);
                    ico(g, 1, r)
                }
            }
        } else {
            let k = g.pick(&[0.5f32, 0.6, 0.75]);
            Mesh {
                v: m.v
                    .iter()
                    .map(|p| [0, 1, 2].map(|i| (p[i] - off[i]) * k + off[i]))
                    .collect(),
                f: m.f.clone(),
            }
        };
        surface(t, &inner);
    }
    // the surfaces' volume geometries
    let dims = [0, 1, 2].map(|_| g.int(8, 20));
    let mut first: Option<[f32; 15]> = None;
    for s in 0..1 + usize::from(two) {
        let valid = !g.chance(5);
        ix(t, i64::from(valid));
        let same = s == 1 && g.chance(2);
        let d = if same {
            dims
        } else {
            [0, 1, 2].map(|_| g.int(8, 20))
        };
        let d = if s == 0 { dims } else { d };
        for x in d {
            ix(t, x);
        }
        if same && let Some(v) = first {
            for x in v {
                fv(t, x);
            }
        } else {
            let v = geom(t, g, heavy);
            first.get_or_insert(v);
        }
    }
    let gdiag = if g.chance(8) { 0x1000_0040u64 } else { 0 };
    ix(t, gdiag as i64);
    ix(t, if g.chance(8) { 1 } else { -1 });
    // volumes
    let nvol = g.int(1, 3);
    ix(t, nvol);
    let mut vdims = Vec::new();
    for _ in 0..nvol {
        ix(t, g.pick(&[0, 0, 0, 0, 1, 3, 4]));
        let kind = g.below(4);
        let d = if kind == 2 {
            [0, 1, 2].map(|_| g.int(4, 20))
        } else {
            dims
        };
        for x in d {
            ix(t, x);
        }
        vdims.push(d);
        match (kind, first) {
            (0 | 2, Some(v)) => {
                for x in v {
                    fv(t, x);
                }
            }
            _ => {
                geom(t, g, heavy);
            }
        }
        ix(t, if g.chance(3) { g.int(1, 3) } else { 0 });
    }
    let nsurf = 1 + i64::from(two);
    let pt = |t: &mut Vec<String>, g: &mut Gen| {
        for _ in 0..3 {
            let x = if heavy && g.chance(20) {
                f64::from(f32::from_bits(g.pick(&SPECIAL32)))
            } else {
                g.int(-160, 160) as f64 / 16.0
            };
            t.push(format!("{:016x}", x.to_bits()));
        }
    };
    // a destination: none, or another volume (of the source's extent four times in five, when
    // there is one; MRIintersect refuses other extents)
    let other = |g: &mut Gen, v: i64| -> i64 {
        if nvol == 1 || g.chance(3) {
            return -1;
        }
        let same: Vec<i64> = (0..nvol)
            .filter(|&d| d != v && vdims[d as usize] == vdims[v as usize])
            .collect();
        if !same.is_empty() && !g.chance(5) {
            return same[g.below(same.len() as u64) as usize];
        }
        let mut d = g.int(0, nvol - 1);
        if d == v {
            d = (d + 1) % nvol;
        }
        d
    };
    let res = |t: &mut Vec<String>, g: &mut Gen| {
        let r = if heavy && g.chance(10) {
            -1.0f64
        } else {
            g.pick(&[1.0, 1.0, 0.5, 2.0, 1.5, 0.75])
        };
        t.push(format!("{:016x}", r.to_bits()));
    };
    let nops = g.int(1, 4);
    ix(t, nops);
    for _ in 0..nops {
        let s = g.int(0, nsurf - 1);
        let v = g.int(0, nvol - 1);
        match g.below(12) {
            0 | 1 => {
                t.push(g.pick(&["r2v", "v2r", "r2vc", "v2rc"]).into());
                ix(t, s);
                ix(t, v);
                pt(t, g);
            }
            2 => {
                t.push("map".into());
                for _ in 0..2 {
                    ix(t, g.int(0, nsurf - 1));
                    ix(t, g.int(0, nvol - 1));
                    let n = g.int(1, 3);
                    ix(t, n);
                    for _ in 0..n {
                        pt(t, g);
                    }
                }
            }
            3 | 4 => {
                t.push("shl".into());
                ix(t, s);
                ix(t, v);
                let d = other(g, v);
                ix(t, d);
                ix(t, i64::from(!g.chance(4)));
            }
            5 | 6 => {
                t.push("rib".into());
                ix(t, nsurf - 1);
                ix(t, 0);
                ix(t, v);
                let d = other(g, v);
                ix(t, d);
            }
            7 => {
                t.push("bbv".into());
                ix(t, s);
                res(t, g);
            }
            8 | 9 => {
                t.push("fil".into());
                ix(t, s);
                res(t, g);
                ix(t, if g.chance(2) { -1 } else { v });
            }
            _ => {
                t.push("bbf".into());
                ix(t, s);
                res(t, g);
            }
        }
    }
}

/// A volume as the probe prints it: its extent, type, frames, voxel sizes, direction cosines,
/// centre and `ras_good_flag`, then its voxels (frame, slice, row, column) as runs `<bits>x<n>`,
/// and `E`.
pub(super) fn fli_vol(g: &mut Globals, err: &mut dyn Write, m: Option<&Mri>, o: &mut Out) {
    let Some(m) = m else {
        o.s("NULL");
        return;
    };
    let v = &m.vg;
    for x in [v.width, v.height, v.depth, m.mtype, m.nframes] {
        o.i(i64::from(x));
    }
    for x in [
        v.xsize, v.ysize, v.zsize, v.x_r, v.x_a, v.x_s, v.y_r, v.y_a, v.y_s, v.z_r, v.z_a, v.z_s,
        v.c_r, v.c_a, v.c_s,
    ] {
        o.f(x);
    }
    o.i(i64::from(v.ras_good_flag));
    let mut run: Option<(u32, u64)> = None;
    for f in 0..m.nframes {
        for s in 0..v.depth {
            for r in 0..v.height {
                for c in 0..v.width {
                    let x = mri_get_vox_val(g, err, m, c, r, s, f, 0)
                        .unwrap_or(0.0)
                        .to_bits();
                    run = match run {
                        Some((b, n)) if b == x => Some((b, n + 1)),
                        Some((b, n)) => {
                            o.s(&format!("{b:08x}x{n}"));
                            Some((x, 1))
                        }
                        None => Some((x, 1)),
                    };
                }
            }
        }
    }
    if let Some((b, n)) = run {
        o.s(&format!("{b:08x}x{n}"));
    }
    o.s("E");
}

/// `vols[a]` and `vols[b]` (`a != b`), the second mutable.
pub(super) fn pair(vols: &mut [Mri], a: usize, b: usize) -> (&Mri, &mut Mri) {
    if a < b {
        let (l, r) = vols.split_at_mut(b);
        (&l[a], &mut r[0])
    } else {
        let (l, r) = vols.split_at_mut(a);
        (&r[0], &mut l[b])
    }
}

pub(super) fn ret_vol(
    g: &mut Globals,
    err: &mut dyn Write,
    r: Ret<Mri>,
    given: Option<&Mri>,
    o: &mut Out,
) {
    match r {
        Ret::New(m) => {
            o.s("N");
            fli_vol(g, err, Some(&m), o);
        }
        Ret::Given => {
            o.s("G");
            fli_vol(g, err, given, o);
        }
        Ret::Null => o.s("NULL"),
    }
}

pub(super) fn fli_case(cx: &mut Ctx, t: &mut Toks, o: &mut Out) -> Result<(), Fatal> {
    let td = tempfile::tempdir().expect("a work folder");
    let dir = td.path();
    std::fs::create_dir(dir.join("d")).expect("the folder d");
    cx.g.progname = "fssurfio".into();
    let two = t.i() != 0;
    let mut files = Vec::new();
    for k in 0..1 + usize::from(two) {
        let bytes = t.h();
        let (nv, nf) = (t.i(), t.i());
        let name = format!("d/lh.s{k}");
        std::fs::write(dir.join(&name), bytes).expect("the surface file");
        files.push((name, nv, nf));
    }
    let env = Environment::from_pairs(vec![("SURFER_SIDEDOOR".to_owned(), "1".to_owned())]);
    let d = Some(dir);
    let (mut so, mut se) = (cx.a.clone(), cx.b.clone());
    let mut io = coords::Io {
        out: &mut so,
        err: &mut se,
        env: &env,
    };
    let g = &mut cx.g;
    let sg = &mut cx.sg;
    g.errno = 0;
    let mut surfs = Vec::new();
    for (name, nv, nf) in &files {
        let Some(s) = readwrite::read(g, sg, &mut io, d, name, true)? else {
            o.s("NULL");
            return Ok(());
        };
        if *nv != s.nvertices || *nf != s.nfaces {
            o.i(i64::from(s.nvertices));
            o.i(i64::from(s.nfaces));
            o.s("COUNTS");
            return Ok(());
        }
        surfs.push(s);
    }
    for s in surfs.iter_mut() {
        let vg = &mut s.vg;
        vg.valid = t.i();
        (vg.width, vg.height, vg.depth) = (t.i(), t.i(), t.i());
        (vg.xsize, vg.ysize, vg.zsize) = (t.f(), t.f(), t.f());
        (vg.x_r, vg.x_a, vg.x_s) = (t.f(), t.f(), t.f());
        (vg.y_r, vg.y_a, vg.y_s) = (t.f(), t.f(), t.f());
        (vg.z_r, vg.z_a, vg.z_s) = (t.f(), t.f(), t.f());
        (vg.c_r, vg.c_a, vg.c_s) = (t.f(), t.f(), t.f());
    }
    g.gdiag = t.i() as u32 as u64;
    g.gdiag_no = t.i();
    let nvol = t.i();
    let mut vols: Vec<Mri> = Vec::new();
    for _ in 0..nvol {
        let ty = t.i();
        let (w, h, dd) = (t.i(), t.i(), t.i());
        let mut v = mri_alloc(g, io.out, io.err, w, h, dd, ty)?;
        let vg = &mut v.vg;
        (vg.xsize, vg.ysize, vg.zsize) = (t.f(), t.f(), t.f());
        (vg.x_r, vg.x_a, vg.x_s) = (t.f(), t.f(), t.f());
        (vg.y_r, vg.y_a, vg.y_s) = (t.f(), t.f(), t.f());
        (vg.z_r, vg.z_a, vg.z_s) = (t.f(), t.f(), t.f());
        (vg.c_r, vg.c_a, vg.c_s) = (t.f(), t.f(), t.f());
        reinit_cache(g, io.out, io.err, &mut v.vg)?;
        let fill = t.i();
        if fill != 0 {
            for s in 0..dd {
                for r in 0..h {
                    for c in 0..w {
                        let x = ((c + 2 * r + 3 * s + fill) % 4) as f32;
                        mri_set_vox_val(g, io.err, &mut v, c, r, s, 0, x, 0)?;
                    }
                }
            }
        }
        vols.push(v);
    }
    let nops = t.i();
    for _ in 0..nops {
        let op = t.next();
        o.s(op);
        match op {
            "r2v" | "v2r" | "r2vc" | "v2rc" => {
                let (s, v) = (t.i() as usize, t.i() as usize);
                let (a, b, c) = (t.d(), t.d(), t.d());
                let (m, vol) = (&surfs[s], &vols[v]);
                let p = match op {
                    "r2v" => sras::mris_surface_ras_to_voxel(g, &mut io, m, vol, a, b, c)?,
                    "v2r" => sras::mris_surface_ras_from_voxel(g, &mut io, m, vol, a, b, c)?,
                    "r2vc" => {
                        sras::mris_surface_ras_to_voxel_cached(g, sg, &mut io, m, vol, a, b, c)?
                    }
                    _ => sras::mris_surface_ras_from_voxel_cached(g, sg, &mut io, m, vol, a, b, c)?,
                };
                p.iter().for_each(|&x| o.d(x));
            }
            "map" => {
                let (s, v) = (t.i() as usize, t.i() as usize);
                let mut map = sras::mris_make_ras2voxel_map(g, &mut io, &vols[v], &surfs[s])?;
                for k in 0..2 {
                    if k == 1 {
                        let (s, v) = (t.i() as usize, t.i() as usize);
                        sras::mris_load_ras2voxel_map(g, &mut io, &mut map, &vols[v], &surfs[s])?;
                    }
                    let n = t.i();
                    for _ in 0..n {
                        let (a, b, c) = (t.d(), t.d(), t.d());
                        let p = sras::mris_use_ras2voxel_map(g, &mut io, &mut map, a, b, c)?;
                        p.iter().for_each(|&x| o.d(x));
                    }
                }
                sras::mris_free_ras2voxel_map(map);
            }
            "shl" => {
                let (s, v, di, clear) = (t.i() as usize, t.i() as usize, t.i(), t.i());
                if di >= 0 {
                    let (src, dst) = pair(&mut vols, v, di as usize);
                    let r = mriflood::mris_shell(g, sg, &mut io, src, &surfs[s], Some(dst), clear)?;
                    let given = &vols[di as usize];
                    ret_vol(g, io.err, r, Some(given), o);
                } else {
                    let r = mriflood::mris_shell(g, sg, &mut io, &vols[v], &surfs[s], None, clear)?;
                    ret_vol(g, io.err, r, None, o);
                }
            }
            "rib" => {
                let (si, so_, v, di) = (t.i() as usize, t.i() as usize, t.i() as usize, t.i());
                if di >= 0 {
                    let (src, dst) = pair(&mut vols, v, di as usize);
                    let r = mriflood::mris_ribbon(
                        g,
                        sg,
                        &mut io,
                        &surfs[si],
                        &surfs[so_],
                        src,
                        Some(dst),
                    )?;
                    let given = &vols[di as usize];
                    ret_vol(g, io.err, r, Some(given), o);
                } else {
                    let r = mriflood::mris_ribbon(
                        g,
                        sg,
                        &mut io,
                        &surfs[si],
                        &surfs[so_],
                        &vols[v],
                        None,
                    )?;
                    ret_vol(g, io.err, r, None, o);
                }
            }
            "bbv" => {
                let (s, res) = (t.i() as usize, t.d());
                let r = mriflood::mris_make_bounding_volume(g, &mut io, &surfs[s], res)?;
                fli_vol(g, io.err, Some(&r), o);
            }
            "fil" => {
                let (s, res, di) = (t.i() as usize, t.d(), t.i());
                if di >= 0 {
                    let dst = &mut vols[di as usize];
                    let r = mriflood::mris_fill_interior(
                        g,
                        sg,
                        &mut io,
                        &mut surfs[s],
                        res,
                        Some(dst),
                    )?;
                    let given = &vols[di as usize];
                    ret_vol(g, io.err, r, Some(given), o);
                } else {
                    let r = mriflood::mris_fill_interior(g, sg, &mut io, &mut surfs[s], res, None)?;
                    ret_vol(g, io.err, r, None, o);
                }
            }
            "bbf" => {
                let (s, res) = (t.i() as usize, t.d());
                let mut b = mriflood::mris_make_bounding_volume(g, &mut io, &surfs[s], res)?;
                let r =
                    mriflood::mris_fill_interior(g, sg, &mut io, &mut surfs[s], res, Some(&mut b))?;
                ret_vol(g, io.err, r, Some(&b), o);
            }
            _ => panic!("fli op {op}"),
        }
    }
    Ok(())
}

/// `flr` (`fssurfio.cpp`, relay 32 of track D): a recorded head's result as its extent, type,
/// frames, geometry, the count of voxels that are not 0 and the FNV-1a of its voxels' bytes.
fn flr_put(g: &mut Globals, err: &mut dyn Write, m: Option<&Mri>, o: &mut Out) {
    let Some(m) = m else {
        o.s("NULL");
        return;
    };
    let v = &m.vg;
    for x in [v.width, v.height, v.depth, m.mtype, m.nframes] {
        o.i(i64::from(x));
    }
    for x in [
        v.xsize, v.ysize, v.zsize, v.x_r, v.x_a, v.x_s, v.y_r, v.y_a, v.y_s, v.z_r, v.z_a, v.z_s,
        v.c_r, v.c_a, v.c_s,
    ] {
        o.f(x);
    }
    let mut nz = 0i64;
    for f in 0..m.nframes {
        for s in 0..v.depth {
            for r in 0..v.height {
                for c in 0..v.width {
                    let x = mri_get_vox_val(g, err, m, c, r, s, f, 0).unwrap_or(0.0);
                    nz += i64::from(x != 0.0);
                }
            }
        }
    }
    o.i(nz);
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in m.chunk.as_deref().unwrap_or(&[]) {
        h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    o.s(&format!("{h:016x}"));
}

/// `flr fil <surface> <volume>`, `flr rib <inner> <outer> <volume>`, `flr bbf <surface>
/// <resolution>`: the recorded heads' calls (`real.py`), as `fssurfio.cpp`'s.
pub(super) fn flr_case(cx: &mut Ctx, t: &mut Toks, o: &mut Out) -> Result<(), Fatal> {
    cx.g.progname = "fssurfio".into();
    // relay 35 of track D: a GIFTI file's `Date` (`flr crv`) the same on both sides
    let env = Environment::from_pairs(vec![
        ("SURFER_SIDEDOOR".to_owned(), "1".to_owned()),
        (
            "FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING".to_owned(),
            "probe date".to_owned(),
        ),
    ]);
    let (mut so, mut se) = (cx.a.clone(), cx.b.clone());
    let mut io = coords::Io {
        out: &mut so,
        err: &mut se,
        env: &env,
    };
    let g = &mut cx.g;
    let sg = &mut cx.sg;
    let op = t.next();
    o.s(op);
    let surf = |g: &mut Globals, sg: &mut SurfGlobals, io: &mut coords::Io, p: &str| {
        readwrite::read(g, sg, io, None, p, true).map(|s| s.expect("the surface"))
    };
    let vol = |g: &mut Globals, io: &mut coords::Io, p: &str| {
        larmorx_freesurfer_io::mriio::mri_read(
            g,
            io.out,
            io.err,
            io.env,
            None,
            p,
            larmorx_freesurfer_io::identify::MRI_VOLUME_TYPE_UNKNOWN,
            true,
            -1,
            -1,
        )
        .map(|v| v.expect("the volume"))
    };
    match op {
        "fil" => {
            let mut s = surf(g, sg, &mut io, t.next())?;
            let v = vol(g, &mut io, t.next())?;
            let mut d =
                larmorx_freesurfer_mri::copy::mri_copy(g, io.out, io.err, &v, None)?.unwrap_new();
            larmorx_freesurfer_mri::mri::mri_copy_header(g, io.out, io.err, &v, Some(&mut d))?;
            mriflood::mris_fill_interior(g, sg, &mut io, &mut s, 0.0, Some(&mut d))?;
            flr_put(g, io.err, Some(&d), o);
        }
        "rib" => {
            let inner = surf(g, sg, &mut io, t.next())?;
            let outer = surf(g, sg, &mut io, t.next())?;
            let v = vol(g, &mut io, t.next())?;
            let r = mriflood::mris_ribbon(g, sg, &mut io, &inner, &outer, &v, None)?;
            flr_put(g, io.err, r.into_new().as_ref(), o);
        }
        "bbf" => {
            let mut s = surf(g, sg, &mut io, t.next())?;
            let res = t.d();
            let mut b = mriflood::mris_make_bounding_volume(g, &mut io, &s, res)?;
            mriflood::mris_fill_interior(g, sg, &mut io, &mut s, res, Some(&mut b))?;
            flr_put(g, io.err, Some(&b), o);
        }
        "crv" => {
            // relay 35 of track D: `fssurfio.cpp`'s `flr crv` (a recorded curvature file read,
            // written in five formats into a work folder, read back)
            let mut s = surf(g, sg, &mut io, t.next())?;
            let cf = t.next().to_owned();
            let td = tempfile::tempdir().expect("a work folder");
            let dir = td.path();
            let fnv = |b: &[u8], o: &mut Out| {
                let mut h: u64 = 0xcbf2_9ce4_8422_2325;
                for &c in b {
                    h = (h ^ u64::from(c)).wrapping_mul(0x0000_0100_0000_01b3);
                }
                o.s(&format!("{h:016x}"));
            };
            let curv_fnv = |s: &Mris, o: &mut Out| {
                let mut b = Vec::new();
                for v in 0..s.nvertices.max(0) as usize {
                    b.extend_from_slice(&s.vertex(v).curv.to_bits().to_le_bytes());
                }
                fnv(&b, o);
                o.f(s.max_curv);
                o.f(s.min_curv);
            };
            let r = curvfile::read_curvature_file(g, sg, &mut io, None, &mut s, &cf, None, None)?;
            o.i(i64::from(r));
            curv_fnv(&s, o);
            // five stems: a GIFTI file beside a file of its stem would stop the read-back
            for nm in ["./o", "./m.mgz", "./n.nii.gz", "./g.gii", "./v.vtk"] {
                let r = curvfile::write_curvature(g, &mut io, Some(dir), &mut s, nm, None)?;
                o.i(i64::from(r));
            }
            let mut files = Vec::new();
            list_files(dir, "", &mut files);
            files.sort();
            let slurp = |n: &str| std::fs::read(dir.join(n)).unwrap_or_default();
            for n in &files {
                o.h(Some(n.as_bytes()));
                let b = slurp(n);
                if n.ends_with(".gii") {
                    fnv(&gii_normal(&b), o);
                } else {
                    fnv(&b, o);
                }
            }
            let written = files
                .iter()
                .filter(|n| n.ends_with(".o"))
                .map(|n| slurp(n))
                .next_back()
                .unwrap_or_default();
            o.i(i64::from(written == std::fs::read(&cf).unwrap_or_default()));
            for n in &files {
                if !n.ends_with(".o") && !n.contains(".mgz") {
                    continue;
                }
                for v in 0..s.nvertices.max(0) as usize {
                    s.vertex_mut(v).curv = 0.0;
                }
                let r = curvfile::read_curvature_file(
                    g,
                    sg,
                    &mut io,
                    Some(dir),
                    &mut s,
                    &format!("./{n}"),
                    None,
                    None,
                )?;
                o.i(i64::from(r));
                curv_fnv(&s, o);
            }
        }
        "pvw" => {
            // relay 36 of track D: `fssurfio.cpp`'s `flr pvw` (a recorded per-vertex file read as
            // values; the patch, the normals, the values into a volume; read back)
            let mut s = surf(g, sg, &mut io, t.next())?;
            let cf = t.next().to_owned();
            let td = tempfile::tempdir().expect("a work folder");
            let dir = td.path();
            let fnv = |b: &[u8], o: &mut Out| {
                let mut h: u64 = 0xcbf2_9ce4_8422_2325;
                for &c in b {
                    h = (h ^ u64::from(c)).wrapping_mul(0x0000_0100_0000_01b3);
                }
                o.s(&format!("{h:016x}"));
            };
            let field_fnv = |s: &Mris, normals: bool, o: &mut Out| {
                let mut b = Vec::new();
                for v in 0..s.nvertices.max(0) as usize {
                    let x = s.vertex(v);
                    if normals {
                        for f in [x.nx, x.ny, x.nz] {
                            b.extend_from_slice(&f.to_bits().to_le_bytes());
                        }
                    } else {
                        b.extend_from_slice(&x.val.to_bits().to_le_bytes());
                    }
                }
                fnv(&b, o);
            };
            let r = valfile::read_values(g, sg, &mut io, None, &mut s, &cf)?;
            o.i(i64::from(r));
            field_fnv(&s, false, o);
            o.i(i64::from(valfile::write_patch(
                g,
                &mut io,
                Some(dir),
                &mut s,
                "./p.patch",
            )));
            let r = valfile::write_normals(g, &mut io, Some(dir), &s, "./n.mgz")?;
            o.i(i64::from(r));
            let mut given = larmorx_freesurfer_mri::mri::mri_alloc(
                g,
                io.out,
                io.err,
                s.nvertices,
                1,
                1,
                larmorx_freesurfer_mri::mri::MRI_FLOAT,
            )?;
            let r =
                valfile::write_into_volume(g, &mut io, &s, Some(&mut given), valfile::VERTEX_VALS)?;
            o.i(i64::from(matches!(r, valfile::IntoVolume::Given)));
            let mut b = Vec::new();
            for v in 0..s.nvertices {
                let x = larmorx_freesurfer_mri::voxel::mri_get_vox_val(
                    g, io.err, &given, v, 0, 0, 0, 0,
                )?;
                b.extend_from_slice(&x.to_bits().to_le_bytes());
            }
            fnv(&b, o);
            for v in 0..s.nvertices.max(0) as usize {
                let x = s.vertex_mut(v);
                (x.nx, x.ny, x.nz) = (0.0, 0.0, 0.0);
            }
            o.i(i64::from(valfile::read_normals(
                g,
                &mut io,
                Some(dir),
                &mut s,
                "./n.mgz",
            )?));
            field_fnv(&s, true, o);
            let r = valfile::read_values(g, sg, &mut io, Some(dir), &mut s, "./n.mgz")?;
            o.i(i64::from(r));
            field_fnv(&s, false, o);
            let mut files = Vec::new();
            list_files(dir, "", &mut files);
            files.sort();
            for n in &files {
                o.h(Some(n.as_bytes()));
                fnv(&std::fs::read(dir.join(n)).unwrap_or_default(), o);
            }
        }
        "vps" => {
            // relay 36 of track D: `fssurfio.cpp`'s `flr vps` (a recorded surface's other
            // files' positions: canonical, original properties, pial, white, current)
            let sn = t.next().to_owned();
            let mut s = surf(g, sg, &mut io, &sn)?;
            let (sph, swm, pial) = (t.next(), t.next(), t.next());
            o.i(i64::from(vpos::read_canonical_coordinates(
                g, sg, &mut io, None, &mut s, sph,
            )?));
            let r = vpos::read_original_properties(g, sg, &mut io, None, &mut s, Some(swm))?;
            o.i(i64::from(r));
            let r = vpos::read_pial_coordinates(g, sg, &mut io, None, &mut s, Some(pial))?;
            o.i(i64::from(r));
            let r = vpos::read_white_coordinates(g, sg, &mut io, None, &mut s, Some(&sn))?;
            o.i(i64::from(r));
            o.i(i64::from(vpos::read_vertex_positions(
                g, sg, &mut io, None, &mut s, pial,
            )?));
            for set in 0..8 {
                let mut h: u64 = 0xcbf2_9ce4_8422_2325;
                for v in 0..s.nvertices.max(0) as usize {
                    let x = s.vertex(v);
                    let f = match set {
                        0 => [x.x, x.y, x.z],
                        1 => [x.cx, x.cy, x.cz],
                        2 => [x.origx, x.origy, x.origz],
                        3 => [x.pialx, x.pialy, x.pialz],
                        4 => [x.whitex, x.whitey, x.whitez],
                        5 => [x.theta, x.phi, 0.0],
                        6 => [x.area, x.origarea, 0.0],
                        _ => [x.nx, x.ny, x.nz],
                    };
                    for c in f {
                        for b in c.to_bits().to_le_bytes() {
                            h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
                        }
                    }
                }
                o.s(&format!("{h:016x}"));
            }
            o.i(i64::from(s.status.0));
            o.f(s.total_area);
            o.f(s.orig_area);
            o.d(s.radius);
        }
        "lbl" => {
            // relay 37 of track D: `fssurfio.cpp`'s `flr lbl` (a recorded label on its white
            // surface: the area, the marks, erosion and dilation of copies, the mask, the
            // inversion)
            let mut s = surf(g, sg, &mut io, t.next())?;
            let ln = t.next();
            let a = larmorx_freesurfer_io::label::label_read(
                g, io.env, io.out, io.err, None, None, ln,
            )?
            .expect("the label");
            let env2 = Environment::from_pairs(vec![
                ("SURFER_SIDEDOOR".to_owned(), "1".to_owned()),
                ("SUBJECTS_DIR".to_owned(), "/".to_owned()),
            ]);
            let mut io = coords::Io {
                out: io.out,
                err: io.err,
                env: &env2,
            };
            let flush = |hb: &mut Vec<u8>, o: &mut Out| {
                o.s(&format!("{:016x}", super::mpx::fnv64(hb)));
                hb.clear();
            };
            let pts = |l: &larmorx_freesurfer_io::label::Label, o: &mut Out| {
                o.i(i64::from(l.n_points));
                let mut hb = Vec::new();
                for p in &l.lv[..l.n_points.max(0) as usize] {
                    hb.extend_from_slice(&p.vno.to_le_bytes());
                    for f in [p.x, p.y, p.z] {
                        hb.extend_from_slice(&f.to_le_bytes());
                    }
                    hb.push(p.deleted);
                    hb.extend_from_slice(&p.stat.to_le_bytes());
                }
                flush(&mut hb, o);
            };
            let mut hb = Vec::new();
            o.d(labelsurf::label_area(g, &a, &s));
            larmorx_freesurfer_surf::discrete::clear_marks(&mut s);
            o.i(i64::from(labelsurf::label_mark_surface(
                &mut io, &a, &mut s,
            )));
            for v in 0..s.nvertices.max(0) as usize {
                hb.extend_from_slice(&s.vertex(v).marked.to_le_bytes());
            }
            flush(&mut hb, o);
            larmorx_freesurfer_surf::discrete::clear_marks(&mut s);
            let mut e = larmorx_freesurfer_io::label::label_copy(g, io.env, io.err, &a, None)?;
            o.i(i64::from(labelsurf::label_erode(
                g, &mut io, &mut e, &mut s, 2,
            )?));
            pts(&e, o);
            let mut dl = larmorx_freesurfer_io::label::label_copy(g, io.env, io.err, &a, None)?;
            o.i(i64::from(labelsurf::label_dilate(
                g,
                &mut io,
                &mut dl,
                &mut s,
                2,
                larmorx_freesurfer_surf::views::CURRENT_VERTICES,
                None,
            )?));
            pts(&dl, o);
            match labelsurf::mris_label2mask(g, &mut io, &s, &a, None, 0, false)? {
                Ret::New(m) => {
                    for v in 0..s.nvertices.max(0) {
                        hb.extend_from_slice(
                            &mri_get_vox_val(g, io.err, &m, v, 0, 0, 0, 0)?.to_le_bytes(),
                        );
                    }
                    flush(&mut hb, o);
                }
                _ => o.s("NULL"),
            }
            let inv = labelsurf::mris_label_invert(g, &mut io, &s, &a)?.expect("the inversion");
            pts(&inv, o);
        }
        "war" => {
            // relay 38 of track D: `fssurfio.cpp`'s `flr war` (mris_place_surface --area-map: the
            // surface read, its metric properties, MRISwriteArea; the file against the recorded one)
            let sn = t.next();
            let mut s = surf(g, sg, &mut io, sn)?;
            let rec = t.next();
            larmorx_freesurfer_surf::mp::compute_metric_properties(g, sg, &mut io, &mut s)?;
            let td = tempfile::tempdir().expect("a work folder");
            // a name with a folder and the hemisphere first, kept as given (a name without a
            // folder goes beside the surface)
            let base = sn.rsplit('/').next().unwrap_or(sn);
            let name = td.path().join(format!("{}.w.area", &base[..2]));
            let name = name.to_string_lossy().into_owned();
            let st =
                larmorx_freesurfer_surf::curvfile::write_area(g, &mut io, None, &mut s, &name)?;
            o.i(i64::from(st));
            let w = std::fs::read(&name).unwrap_or_default();
            let r = std::fs::read(rec).unwrap_or_default();
            o.i(w.len() as i64);
            o.s(&format!("{:016x}", super::mpx::fnv64(&w)));
            o.s(if w == r { "SAME" } else { "DIFF" });
        }
        "rmi" => {
            // relay 44 of track D: `fssurfio.cpp`'s `flr rmi` (MRISremoveIntersections on a
            // recorded surface)
            let mut s = surf(g, sg, &mut io, t.next())?;
            let fill = t.i();
            o.i(i64::from(
                larmorx_freesurfer_deform::intersect::remove_intersections(
                    g, &mut io, &mut s, fill,
                )?,
            ));
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            let mut nm = 0i64;
            for vno in 0..s.nvertices.max(0) as usize {
                let v = s.vertex(vno);
                for x in [v.x, v.y, v.z] {
                    for b in x.to_le_bytes() {
                        h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
                    }
                }
                nm += i64::from(v.marked != 0);
            }
            o.s(&format!("{h:016x}"));
            o.i(nm);
        }
        "cds" => {
            // relay 44 of track D: `fssurfio.cpp`'s `flr cds` (MRIScomputeDistanceToSurface into a
            // float clone of a recorded volume)
            let mut s = surf(g, sg, &mut io, t.next())?;
            let v = vol(g, &mut io, t.next())?;
            let mut d = larmorx_freesurfer_volume::frames::mri_clone_different_type(
                g,
                io.out,
                io.err,
                &v,
                larmorx_freesurfer_mri::mri::MRI_FLOAT,
            )?;
            let res = d.vg.xsize;
            larmorx_freesurfer_surf::surfmri::compute_distance_to_surface(
                g,
                sg,
                &mut io,
                &mut s,
                Some(&mut d),
                res,
            )?;
            flr_put(g, io.err, Some(&d), o);
        }
        "cdn" => {
            // relay 44 of track D: `fssurfio.cpp`'s `flr cdn` (MRIScomputeDistanceToSurface into a
            // new volume)
            let mut s = surf(g, sg, &mut io, t.next())?;
            let res = t.f();
            let r = larmorx_freesurfer_surf::surfmri::compute_distance_to_surface(
                g, sg, &mut io, &mut s, None, res,
            )?;
            flr_put(g, io.err, r.into_new().as_ref(), o);
        }
        "mki" => {
            // relay 39 of track D: `fssurfio.cpp`'s `flr mki` (mrisMarkIntersections on a recorded
            // surface)
            let mut s = surf(g, sg, &mut io, t.next())?;
            let fill = t.i();
            o.i(i64::from(
                larmorx_freesurfer_surf::props10::mris_mark_intersections(
                    g, &mut io, &mut s, fill,
                )?,
            ));
            let nv = s.nvertices.max(0) as usize;
            let marked: Vec<usize> = (0..nv).filter(|&v| s.vertex(v).marked != 0).collect();
            o.i(marked.len() as i64);
            for v in marked {
                o.i(v as i64);
            }
            if fill != 0 {
                let mx = (0..nv)
                    .map(|v| s.vertex(v).undefval)
                    .max()
                    .unwrap_or(0)
                    .max(0);
                o.i(i64::from(mx));
                let mut c = vec![0i64; mx as usize + 1];
                for v in 0..nv {
                    let u = s.vertex(v).undefval;
                    if u > 0 {
                        c[u as usize] += 1;
                    }
                }
                for k in 1..=mx as usize {
                    o.i(c[k]);
                }
            }
        }
        "top" => {
            // relay 42 of track D: `fssurfio.cpp`'s `flr top` (mrisurf_topology.cpp's rest on a
            // recorded surface and label)
            let sf = t.next().to_owned();
            let lf = t.next().to_owned();
            let mut s = surf(g, sg, &mut io, &sf)?;
            let counts = |s: &Mris, o: &mut Out| {
                let c = larmorx_freesurfer_surf::toprest::compute_euler_number(s);
                for x in [c.euler, c.nvertices, c.nfaces, c.nedges] {
                    o.i(i64::from(x));
                }
                o.i(i64::from(
                    larmorx_freesurfer_surf::toprest::topological_defect_index(s),
                ));
                o.i(i64::from(
                    larmorx_freesurfer_surf::toprest::count_total_neighbors_in_use(s),
                ));
            };
            let hash = |s: &Mris, o: &mut Out| {
                let mut h = 0xcbf2_9ce4_8422_2325u64;
                let mut put = |x: i32| {
                    for c in x.to_le_bytes() {
                        h = (h ^ u64::from(c)).wrapping_mul(0x0000_0100_0000_01b3);
                    }
                };
                for v in 0..s.nvertices.max(0) as usize {
                    let vt = s.topology(v);
                    put(i32::from(s.vertex(v).ripflag));
                    put(i32::from(vt.num));
                    for k in 0..usize::from(vt.num) {
                        put(vt.f.as_ref().expect("f")[k]);
                        put(i32::from(vt.n.as_ref().expect("n")[k]));
                    }
                    for x in [vt.vnum, vt.v2num, vt.v3num, vt.vtotal] {
                        put(i32::from(x));
                    }
                    for k in 0..vt.vtotal.max(0) as usize {
                        put(vt.v.as_ref().expect("v")[k]);
                    }
                }
                for f in 0..s.nfaces.max(0) as usize {
                    for x in s.face(f).v {
                        put(x);
                    }
                    put(i32::from(s.face(f).ripflag));
                }
                o.s(&format!("{h:016x}"));
            };
            counts(&s, o);
            o.i(i64::from(
                larmorx_freesurfer_surf::toprest::is_surface_valid(g, &mut io, &mut s, 0, 1)?,
            ));
            let l = larmorx_freesurfer_io::label::label_read(
                g, io.env, io.out, io.err, None, None, &lf,
            )?
            .expect("the label");
            for v in 0..s.nvertices.max(0) as usize {
                s.vertex_mut(v).ripflag = 1;
            }
            for n in 0..l.n_points.max(0) as usize {
                let v = l.lv[n].vno;
                if v >= 0 && v < s.nvertices {
                    s.vertex_mut(v as usize).ripflag = 0;
                }
            }
            larmorx_freesurfer_surf::valrest::set_rip_in_faces_with_ripped_vertices(&mut s);
            larmorx_freesurfer_surf::toprest::remove_ripped(g, sg, &mut io, &mut s)?;
            counts(&s, o);
            hash(&s, o);
            larmorx_freesurfer_surf::dist::free_dists_but_not_orig(&mut s);
            larmorx_freesurfer_surf::dist::free_dist_origs(&mut s);
            larmorx_freesurfer_surf::toprest::renumber_removing_ripped_faces_and_vertices(
                g, sg, &mut io, &mut s,
            )?;
            o.i(i64::from(s.nvertices));
            o.i(i64::from(s.nfaces));
            hash(&s, o);
            let mut e = surf(g, sg, &mut io, &sf)?;
            o.i(i64::from(larmorx_freesurfer_surf::toprest::evert_surface(
                g, &mut io, &mut e,
            )?));
            hash(&e, o);
        }
        "sbl" => {
            // relay 42 of track D: `fssurfio.cpp`'s `flr sbl` (the soap bubbles on a recorded
            // surface, its label's vertices free)
            let sf = t.next().to_owned();
            let lf = t.next().to_owned();
            let n = t.i();
            let l = larmorx_freesurfer_io::label::label_read(
                g, io.env, io.out, io.err, None, None, &lf,
            )?
            .expect("the label");
            for w in 0..2 {
                let mut s = surf(g, sg, &mut io, &sf)?;
                for v in 0..s.nvertices.max(0) as usize {
                    s.vertex_mut(v).marked = 1;
                }
                for k in 0..l.n_points.max(0) as usize {
                    let v = l.lv[k].vno;
                    if v >= 0 && v < s.nvertices {
                        s.vertex_mut(v as usize).marked = 0;
                    }
                }
                let r = if w == 1 {
                    larmorx_freesurfer_surf::soap::weighted_soap_bubble_vertex_positions(
                        g, &mut io, &mut s, n,
                    )?
                } else {
                    larmorx_freesurfer_surf::soap::soap_bubble_vertex_positions(
                        g, &mut io, &mut s, n,
                    )
                };
                o.i(i64::from(r));
                let mut h = 0xcbf2_9ce4_8422_2325u64;
                for v in 0..s.nvertices.max(0) as usize {
                    let x = s.vertex(v);
                    for c in [x.x, x.y, x.z] {
                        for b in c.to_le_bytes() {
                            h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
                        }
                    }
                }
                o.s(&format!("{h:016x}"));
            }
        }
        "prj" => {
            // relay 43 of track D: `fssurfio.cpp`'s `flr prj` (mrisurf_project.cpp on recorded
            // surfaces)
            use larmorx_freesurfer_surf::mht::Mht;
            use larmorx_freesurfer_surf::project;
            use larmorx_freesurfer_surf::views::CANONICAL_VERTICES;
            let qf = t.next().to_owned();
            let sf = t.next().to_owned();
            fn put4(h: &mut u64, b: [u8; 4]) {
                for c in b {
                    *h = (*h ^ u64::from(c)).wrapping_mul(0x0000_0100_0000_01b3);
                }
            }
            let phash = |m: &Mris, area: bool, o: &mut Out| {
                let mut h = 0xcbf2_9ce4_8422_2325u64;
                for v in 0..m.nvertices.max(0) as usize {
                    let x = m.vertex(v);
                    for c in [x.x, x.y, x.z] {
                        put4(&mut h, c.to_le_bytes());
                    }
                    if area {
                        put4(&mut h, x.area.to_le_bytes());
                    }
                }
                o.s(&format!("{h:016x}"));
                o.i(i64::from(m.status.0));
            };
            let mut q = surf(g, sg, &mut io, &qf)?;
            let mut s = surf(g, sg, &mut io, &sf)?;
            project::project_onto_sphere_src_dst(g, &mut io, &mut q, true, f64::from(100.0f32))?;
            phash(&q, false, o);
            project::project_onto_ellipsoid(g, sg, &mut io, &mut s, false, 0.0, 0.0, 0.0)?;
            phash(&s, false, o);
            let mut s2 = surf(g, sg, &mut io, &sf)?;
            let r = project::radial_project_onto_ellipsoid(
                g, sg, &mut io, &mut s2, true, 0.0, 0.0, 0.0,
            )?
            .expect("a copy");
            phash(&r, false, o);
            let mut q2 = surf(g, sg, &mut io, &qf)?;
            project::spherical_projection(&mut q2);
            phash(&q2, false, o);
            let mut s3 = surf(g, sg, &mut io, &sf)?;
            for v in 0..s3.nvertices.max(0) as usize {
                let x = s3.vertex_mut(v);
                (x.cx, x.cy, x.cz) = (x.x, x.y, x.z);
            }
            let m = Mht::create_face_table_resolution(g, io.err, &s3, CANONICAL_VERTICES, 1.0)?;
            s3.radius = 100.0;
            project::assign_faces(g, io.err, &mut s3, &m, CANONICAL_VERTICES)?;
            let (mut h, mut found) = (0xcbf2_9ce4_8422_2325u64, 0);
            for v in 0..s3.nvertices.max(0) as usize {
                let f = s3.vertex(v).fno;
                put4(&mut h, f.to_le_bytes());
                found += i64::from(f >= 0);
            }
            o.s(&format!("{h:016x}"));
            o.i(found);
            let mut s4 = surf(g, sg, &mut io, &sf)?;
            o.i(i64::from(project::project_onto_cylinder(
                g, sg, &mut io, None, &mut s4, 60.0,
            )?));
            phash(&s4, true, o);
        }
        "lrr" => {
            // relay 43 of track D: `fssurfio.cpp`'s `flr lrr` (the label's rips on a recorded
            // surface and label)
            use larmorx_freesurfer_io::label::{Label, label_read};
            use larmorx_freesurfer_surf::labelsurf;
            let sf = t.next().to_owned();
            let lf = t.next().to_owned();
            fn put4(h: &mut u64, b: [u8; 4]) {
                for c in b {
                    *h = (*h ^ u64::from(c)).wrapping_mul(0x0000_0100_0000_01b3);
                }
            }
            let lhash = |l: &Label, o: &mut Out| {
                let mut h = 0xcbf2_9ce4_8422_2325u64;
                for n in 0..l.n_points.max(0) as usize {
                    let p = &l.lv[n];
                    put4(&mut h, p.vno.to_le_bytes());
                    for x in [p.x, p.y, p.z] {
                        put4(&mut h, x.to_le_bytes());
                    }
                }
                o.s(&format!("{h:016x}"));
            };
            let shash = |s: &Mris, o: &mut Out| {
                let mut h = 0xcbf2_9ce4_8422_2325u64;
                let mut put = |x: i32| put4(&mut h, x.to_le_bytes());
                for v in 0..s.nvertices.max(0) as usize {
                    let vt = s.topology(v);
                    put(i32::from(s.vertex(v).ripflag));
                    put(i32::from(vt.num));
                    for k in 0..usize::from(vt.num) {
                        put(vt.f.as_ref().expect("f")[k]);
                        put(i32::from(vt.n.as_ref().expect("n")[k]));
                    }
                    for x in [vt.vnum, vt.v2num, vt.v3num, vt.vtotal] {
                        put(i32::from(x));
                    }
                    for k in 0..vt.vtotal.max(0) as usize {
                        put(vt.v.as_ref().expect("v")[k]);
                    }
                }
                for f in 0..s.nfaces.max(0) as usize {
                    for x in s.face(f).v {
                        put(x);
                    }
                    put(i32::from(s.face(f).ripflag));
                }
                o.s(&format!("{h:016x}"));
            };
            let mut s = surf(g, sg, &mut io, &sf)?;
            let mut l = label_read(g, io.env, io.out, io.err, None, None, &lf)?.expect("the label");
            for n in (1..l.n_points.max(0) as usize).step_by(2) {
                l.lv[n].vno = -1;
            }
            o.i(i64::from(labelsurf::label_rip_rest_of_surface(
                g, sg, &mut io, &mut l, &mut s, None,
            )?));
            lhash(&l, o);
            shash(&s, o);
            let mut s2 = surf(g, sg, &mut io, &sf)?;
            let mut l2 =
                label_read(g, io.env, io.out, io.err, None, None, &lf)?.expect("the label");
            o.i(i64::from(labelsurf::label_rip_rest_of_surface(
                g,
                sg,
                &mut io,
                &mut l2,
                &mut s2,
                Some(0.5),
            )?));
            lhash(&l2, o);
            shash(&s2, o);
            let mut s3 = surf(g, sg, &mut io, &sf)?;
            o.i(i64::from(labelsurf::label_rip(&mut s3, &l2, 1)));
            shash(&s3, o);
        }
        "mcl" => {
            // relay 43 of track D: `fssurfio.cpp`'s `flr mcl` (the closest searches on recorded
            // surfaces: mri_surf2volseg's, mri_surf2surf's, mri_relabel_hypointensities' and
            // mrisProjectOntoSurface's calls)
            use larmorx_freesurfer_surf::mht::Mht;
            use larmorx_freesurfer_surf::views::CURRENT_VERTICES;
            let w = surf(g, sg, &mut io, t.next())?;
            let p = surf(g, sg, &mut io, t.next())?;
            let sr = surf(g, sg, &mut io, t.next())?;
            let so = surf(g, sg, &mut io, t.next())?;
            fn mix(mut h: u64, b: &[u8]) -> u64 {
                for &c in b {
                    h = (h ^ u64::from(c)).wrapping_mul(0x0000_0100_0000_01b3);
                }
                h
            }
            let put = |o: &mut Out, n: i64, h: u64| {
                o.i(n);
                o.s(&format!("{h:016x}"));
            };
            let m = Mht::create_vertex_table_resolution(g, io.err, &w, CURRENT_VERTICES, 16.0)?;
            for pass in 0..2 {
                let (mut h, mut found) = (0xcbf2_9ce4_8422_2325u64, 0);
                let off = if pass == 1 { 2.0f32 } else { 0.0 };
                for v in 0..p.nvertices.max(0) as usize {
                    let x = p.vertex(v);
                    let (r, d) = m.find_closest_vertex_no_xyz(
                        g,
                        io.err,
                        &w,
                        [x.x + off, x.y + off, x.z + off],
                    )?;
                    found += i64::from(r >= 0);
                    h = mix(mix(h, &r.to_le_bytes()), &d.to_le_bytes());
                }
                put(o, found, h);
            }
            let m = Mht::create_vertex_table_resolution(g, io.err, &sr, CURRENT_VERTICES, 16.0)?;
            let (mut h, mut h2, mut found, mut found2) =
                (0xcbf2_9ce4_8422_2325u64, 0xcbf2_9ce4_8422_2325u64, 0, 0);
            for v in 0..so.nvertices {
                let (r, d) = m.find_closest_vertex_no2(g, io.out, io.err, &sr, &so, v)?;
                found += i64::from(r >= 0);
                h = mix(mix(h, &r.to_le_bytes()), &d.to_le_bytes());
                let r2 = m
                    .find_closest_vertex_set2(g, io.out, io.err, &sr, &so, v)?
                    .map_or(-1, |x| x as i32);
                found2 += i64::from(r2 >= 0);
                h2 = mix(h2, &r2.to_le_bytes());
            }
            put(o, found, h);
            put(o, found2, h2);
            let m = Mht::create_vertex_table(g, io.err, &w, CURRENT_VERTICES)?;
            let (mut h, mut found) = (0xcbf2_9ce4_8422_2325u64, 0);
            for v in 0..p.nvertices.max(0) as usize {
                let x = p.vertex(v);
                let r = m
                    .find_closest_vertex_in_table(g, io.err, &w, [x.x, x.y, x.z], 0)?
                    .map_or(-1, |x| x as i32);
                found += i64::from(r >= 0);
                h = mix(h, &r.to_le_bytes());
            }
            put(o, found, h);
            let m = Mht::create_face_table(g, io.err, &w)?;
            let (mut h, mut found, mut wide) = (0xcbf2_9ce4_8422_2325u64, 0, 0);
            for v in 0..p.nvertices.max(0) as usize {
                let x = p.vertex(v);
                let q = [f64::from(x.x), f64::from(x.y), f64::from(x.z)];
                let (mut fno, mut d) = m.find_closest_face_generic(g, io.err, &w, q, 8.0, 8, 1)?;
                if fno < 0 || d > 0.5 {
                    wide += 1;
                    (fno, d) = m.find_closest_face_generic(g, io.err, &w, q, 1000.0, -1, -1)?;
                }
                found += i64::from(fno >= 0);
                h = mix(mix(h, &fno.to_le_bytes()), &d.to_le_bytes());
            }
            put(o, found, h);
            o.i(wide);
        }
        "maf" => {
            // relay 41 of track D: `fssurfio.cpp`'s `flr maf` (mris_ca_label's mode filter on a
            // recorded annotation)
            let mut s = surf(g, sg, &mut io, t.next())?;
            let af = t.next().to_owned();
            let r = annot::read_annotation(g, sg, &mut io, None, &mut s, &af, -1, None)?;
            o.i(i64::from(r));
            let nv = s.nvertices.max(0) as usize;
            let before: Vec<i32> = (0..nv).map(|v| s.vertex(v).annotation).collect();
            o.i(i64::from(
                larmorx_freesurfer_io::annotation::set_atable_from_ctable(
                    g,
                    io.out,
                    io.err,
                    &mut sg.atable,
                    s.ct.as_ref(),
                ),
            ));
            o.i(i64::from(
                larmorx_freesurfer_surf::valrest::mode_filter_annotations(
                    g, sg, &mut io, None, &mut s, 10,
                )?,
            ));
            let (mut h, mut hv) = (0xcbf2_9ce4_8422_2325u64, 0xcbf2_9ce4_8422_2325u64);
            let mut nch = 0;
            for (v, &b) in before.iter().enumerate() {
                let a = s.vertex(v).annotation;
                for c in a.to_le_bytes() {
                    h = (h ^ u64::from(c)).wrapping_mul(0x0000_0100_0000_01b3);
                }
                if a != b {
                    nch += 1;
                    for c in (v as i32).to_le_bytes() {
                        hv = (hv ^ u64::from(c)).wrapping_mul(0x0000_0100_0000_01b3);
                    }
                }
            }
            o.i(nch);
            o.s(&format!("{h:016x}"));
            o.s(&format!("{hv:016x}"));
        }
        "dvs" => {
            // relay 41 of track D: `fssurfio.cpp`'s `flr dvs` (mri_binarize --dilate-vertex)
            let mut s = surf(g, sg, &mut io, t.next())?;
            let vno = t.i();
            let radius = t.d();
            let m = larmorx_freesurfer_surf::valrest::dilate_vertex_to_sum(
                g,
                sg,
                &mut io,
                vno,
                Some(&mut s),
                None,
                std::f64::consts::PI * radius * radius,
            )?;
            // relay 64 of track D: fssurfio never frees the surface (its child process ends); the
            // port leaves it too, so a timed read (fs-speed's time_surf_read_threads.sh) holds the
            // same work on both sides
            std::mem::forget(s);
            let Some(m) = m else {
                o.s("NULL");
                return Ok(());
            };
            let mut hv = 0xcbf2_9ce4_8422_2325u64;
            let mut n = 0;
            for c in 0..m.vg.width {
                let x =
                    larmorx_freesurfer_mri::voxel::mri_get_vox_val(g, io.err, &m, c, 0, 0, 0, 0)?;
                if x != 0.0 {
                    n += 1;
                    for b in c.to_le_bytes() {
                        hv = (hv ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
                    }
                }
            }
            o.i(n);
            o.s(&format!("{hv:016x}"));
        }
        "sgd" => {
            // relay 38 of track D: `fssurfio.cpp`'s `flr sgd` (the stack measurement: every value
            // 1, one map of the clusters); the port also gives the deepest path of the growth
            let mut s = surf(g, sg, &mut io, t.next())?;
            for v in 0..s.nvertices.max(0) as usize {
                s.vertex_mut(v).val = 1.0;
            }
            let mut deepest = 0usize;
            for v in 0..s.nvertices.max(0) as usize {
                s.vertex_mut(v).undefval = 0;
            }
            let mut c = 1;
            for v in 0..s.nvertices.max(0) as usize {
                if s.vertex(v).undefval == 0 {
                    let (_, d) = larmorx_freesurfer_surf::sclust::grow_surf_cluster_depth(
                        g, &mut io, c, v as i32, &mut s, 0.5, -1.0, 1,
                    );
                    deepest = deepest.max(d);
                    c += 1;
                }
            }
            let (l, n) = larmorx_freesurfer_surf::sclust::map_surf_clusters(
                g, &mut io, &mut s, 0.5, -1.0, 1, 0.0, None, None,
            )?;
            o.i(i64::from(n));
            o.i(i64::from(l.map_or(-1, |l| l[0].nmembers)));
            o.s(&format!("depth {deepest}"));
        }
        "scl" => {
            // relay 38 of track D: `fssurfio.cpp`'s `flr scl` (the label clean-ups on a recorded
            // head, the clusters of |x| at least 20 mm with their table, the clusterwise-p values,
            // the old summary, a growth by distance)
            let mut s = surf(g, sg, &mut io, t.next())?;
            let ln = t.next();
            let a = larmorx_freesurfer_io::label::label_read(
                g, io.env, io.out, io.err, None, None, ln,
            )?
            .expect("the label");
            let env2 = Environment::from_pairs(vec![
                ("SURFER_SIDEDOOR".to_owned(), "1".to_owned()),
                ("SUBJECTS_DIR".to_owned(), "/".to_owned()),
            ]);
            let env3 = Environment::from_pairs(vec![
                ("SURFER_SIDEDOOR".to_owned(), "1".to_owned()),
                ("SUBJECTS_DIR".to_owned(), "/".to_owned()),
                ("USE_FAST_SURF_SMOOTHER".to_owned(), "0".to_owned()),
            ]);
            let (out, err) = (io.out, io.err);
            let mut io = coords::Io {
                out,
                err,
                env: &env2,
            };
            let flush = |hb: &mut Vec<u8>, o: &mut Out| {
                o.s(&format!("{:016x}", super::mpx::fnv64(hb)));
                hb.clear();
            };
            let pts = |l: &larmorx_freesurfer_io::label::Label, o: &mut Out| {
                o.i(i64::from(l.n_points));
                o.i(i64::from(l.max_points));
                let mut hb = Vec::new();
                for p in &l.lv[..l.n_points.max(0) as usize] {
                    hb.extend_from_slice(&p.vno.to_le_bytes());
                    for f in [p.x, p.y, p.z, p.stat] {
                        hb.extend_from_slice(&f.to_le_bytes());
                    }
                }
                flush(&mut hb, o);
            };
            let undef = |s: &Mris, o: &mut Out| {
                let mut hb = Vec::new();
                for v in 0..s.nvertices.max(0) as usize {
                    hb.extend_from_slice(&s.vertex(v).undefval.to_le_bytes());
                }
                flush(&mut hb, o);
            };
            let list =
                |l: &[larmorx_freesurfer_surf::sclust::SurfClusterSum], n: i32, o: &mut Out| {
                    o.i(i64::from(n));
                    let mut hb = Vec::new();
                    for c in &l[..n.max(0) as usize] {
                        hb.extend_from_slice(&c.clusterno.to_le_bytes());
                        hb.extend_from_slice(&c.nmembers.to_le_bytes());
                        for f in [c.area, c.weightvtx, c.weightarea, c.maxval] {
                            hb.extend_from_slice(&f.to_le_bytes());
                        }
                        hb.extend_from_slice(&c.vtxmaxval.to_le_bytes());
                        for f in [
                            c.x, c.y, c.z, c.xxfm, c.yxfm, c.zxfm, c.cx, c.cy, c.cz, c.cxxfm,
                            c.cyxfm, c.czxfm,
                        ] {
                            hb.extend_from_slice(&f.to_le_bytes());
                        }
                        for d in [
                            c.pval_clusterwise,
                            c.pval_clusterwise_low,
                            c.pval_clusterwise_hi,
                        ] {
                            hb.extend_from_slice(&d.to_le_bytes());
                        }
                    }
                    flush(&mut hb, o);
                };
            use larmorx_freesurfer_surf::sclust;
            let l1 = labelsurf::label_remove_islands_surf(g, &mut io, &mut s, &a)?;
            pts(&l1, o);
            undef(&s, o);
            match labelsurf::label_remove_holes_surf(g, &mut io, &mut s, &a)? {
                Some(l) => pts(&l, o),
                None => o.s("NULL"),
            }
            undef(&s, o);
            match labelsurf::label_remove_holes_and_islands_surf(g, &mut io, &mut s, &a)? {
                Some(l) => pts(&l, o),
                None => o.s("NULL"),
            }
            undef(&s, o);
            for v in 0..s.nvertices.max(0) as usize {
                let x = s.vertex(v).x;
                s.vertex_mut(v).val = x;
            }
            let Ret::New(mut tm) =
                larmorx_freesurfer_core::matrix_ops::matrix_identity(g, io.out, io.err, 4, None)?
            else {
                panic!("an identity matrix");
            };
            tm.set_relt(1, 4, 1.5);
            tm.set_relt(2, 2, 0.75);
            let (l, n) = sclust::map_surf_clusters(
                g,
                &mut io,
                &mut s,
                20.0,
                -1.0,
                0,
                10.0,
                Some(&tm),
                None,
            )?;
            let mut l = l.unwrap_or_default();
            list(&l, n, o);
            sclust::dump_surf_cluster_sum(io.out, &l, n);
            undef(&s, o);
            let pv = [1.0, 0.1, 0.01, 0.001, 0.0001];
            for (k, c) in l.iter_mut().enumerate().take(n.max(0) as usize) {
                c.pval_clusterwise = pv[k % 5];
            }
            sclust::set_surface_val_to_cwp(g, &mut s, &l);
            let mut hb = Vec::new();
            for v in 0..s.nvertices.max(0) as usize {
                hb.extend_from_slice(&s.vertex(v).val.to_le_bytes());
            }
            flush(&mut hb, o);
            for v in 0..s.nvertices.max(0) as usize {
                let x = s.vertex(v).x;
                s.vertex_mut(v).val = x;
            }
            let mut io3 = coords::Io {
                out: io.out,
                err: io.err,
                env: &env3,
            };
            let (l2, n2) = sclust::surf_cluster_summary_old(g, &mut io3, &s, Some(&tm))?;
            list(&l2.unwrap_or_default(), n2, o);
            let mut vl = vec![-2i32; s.nvertices.max(0) as usize];
            o.i(i64::from(sclust::grow_by_dist(
                g,
                sg,
                &mut io3,
                &mut s,
                0,
                25.0,
                0,
                -1,
                Some(&mut vl),
            )));
            let mut hb = Vec::new();
            for x in &vl {
                hb.extend_from_slice(&x.to_le_bytes());
            }
            flush(&mut hb, o);
        }
        "smr" => {
            // relay 45 of track D: `fssurfio.cpp`'s `flr smr` (the sampled energies, the distance
            // along the white surface's normals and the overlapping faces on a recorded head)
            use larmorx_freesurfer_surf::mht::Mht;
            use larmorx_freesurfer_surf::views::{
                CANONICAL_VERTICES, CURRENT_VERTICES, PIAL_VERTICES, TMP_VERTICES, WHITE_VERTICES,
            };
            use larmorx_freesurfer_surf::{mp_slow, overlap, positions, project, sampled};
            let (sn, wn, pn, qn) = (t.next(), t.next(), t.next(), t.next());
            let mut sp = surf(g, sg, &mut io, sn)?;
            let mut hb: Vec<u8> = Vec::new();
            let flush = |hb: &mut Vec<u8>, o: &mut Out| {
                o.s(&format!("{:016x}", super::mpx::fnv64(hb)));
                hb.clear();
            };
            let put = |hb: &mut Vec<u8>, f: f32| hb.extend_from_slice(&f.to_le_bytes());
            let puti = |hb: &mut Vec<u8>, i: i32| hb.extend_from_slice(&i.to_le_bytes());
            o.i(i64::from(vpos::read_canonical_coordinates(
                g, sg, &mut io, None, &mut sp, sn,
            )?));
            positions::save_vertex_positions(g, &mut io, &mut sp, TMP_VERTICES)?;
            for (name, which) in [(wn, WHITE_VERTICES), (pn, PIAL_VERTICES)] {
                o.i(i64::from(vpos::read_vertex_positions(
                    g, sg, &mut io, None, &mut sp, name,
                )?));
                mp_slow::compute_normals(g, sg, &mut io, &mut sp);
                positions::save_vertex_positions(g, &mut io, &mut sp, which)?;
                positions::save_normals(g, &mut io, &mut sp, which)?;
            }
            positions::restore_vertex_positions(g, &mut io, &mut sp, TMP_VERTICES)?;
            mp_slow::compute_normals(g, sg, &mut io, &mut sp);
            sp.radius = 100.0;
            let mht = Mht::create_face_table_resolution(g, io.err, &sp, CANONICAL_VERTICES, 1.0)?;
            project::assign_faces(g, io.err, &mut sp, &mht, CANONICAL_VERTICES)?;
            for k in 0..64i64 {
                let vno = (k * i64::from(sp.nvertices) / 64) as usize;
                let (x, y, z) = {
                    let v = sp.vertex(vno);
                    (v.x + 0.5, v.y, v.z)
                };
                let (r, p) = sampled::sample_face_coords_canonical(
                    g,
                    &mut io,
                    &mht,
                    &sp,
                    x,
                    y,
                    z,
                    PIAL_VERTICES,
                )?;
                puti(&mut hb, r);
                for c in p {
                    put(&mut hb, c);
                }
                let e = [
                    sampled::sample_minimization_energy(g, &mut io, &mht, &sp, vno, x, y, z)?,
                    sampled::sample_normal_energy(g, &mut io, &mht, &sp, vno, x, y, z)?,
                    sampled::sample_spring_energy(g, &mut io, &mht, &sp, vno, x, y, z)?,
                    sampled::sample_parallel_energy_at_vertex(g, &mut io, &mht, &sp, vno)?,
                    sampled::sample_parallel_energy(g, &mut io, &mht, &mut sp, vno, x, y, z)?,
                ];
                for f in e {
                    put(&mut hb, f);
                }
            }
            flush(&mut hb, o);
            let w = surf(g, sg, &mut io, wn)?;
            let mw = Mht::create_face_table_resolution(g, io.err, &w, CURRENT_VERTICES, 1.0)?;
            for k in 0..64i64 {
                let vno = (k * i64::from(w.nvertices) / 64) as usize;
                let (p, n) = {
                    let v = w.vertex(vno);
                    ([v.x, v.y, v.z], [v.nx, v.ny, v.nz])
                };
                put(
                    &mut hb,
                    overlap::distance_to_surface(g, &mut io, &w, &mw, p, n)?,
                );
                put(
                    &mut hb,
                    overlap::distance_to_surface(g, &mut io, &w, &mw, p, [-n[0], -n[1], -n[2]])?,
                );
            }
            flush(&mut hb, o);
            let mut q = surf(g, sg, &mut io, qn)?;
            positions::save_vertex_positions(g, &mut io, &mut q, CANONICAL_VERTICES)?;
            let mq = Mht::create_face_table(g, io.err, &q)?;
            let step = if q.nfaces / 200 > 0 {
                q.nfaces / 200
            } else {
                1
            };
            let mut total = 0i64;
            let mut fno = 0;
            while fno < q.nfaces {
                let list =
                    overlap::find_all_overlapping_faces(g, &mut io, &mut q, &mq, fno as usize)?;
                puti(&mut hb, list.len() as i32);
                total += list.len() as i64;
                for f in list {
                    puti(&mut hb, f);
                }
                fno += step;
            }
            o.i(total);
            flush(&mut hb, o);
        }
        "mpx" => {
            // relay 37 of track D: `fssurfio.cpp`'s `flr mpx` (group (e) on a recorded head: the
            // distributions on the white surface with the sphere's canonical coordinates,
            // Ashburner's energy on the sphere, the white surface moved to Talairach space)
            let (wn, sn) = (t.next(), t.next());
            let mut s = surf(g, sg, &mut io, wn)?;
            let mut sp = surf(g, sg, &mut io, sn)?;
            let mut hb: Vec<u8> = Vec::new();
            let flush = |hb: &mut Vec<u8>, o: &mut Out| {
                o.s(&format!("{:016x}", super::mpx::fnv64(hb)));
                hb.clear();
            };
            let put = |hb: &mut Vec<u8>, f: f32| hb.extend_from_slice(&f.to_le_bytes());
            o.i(i64::from(vpos::read_canonical_coordinates(
                g, sg, &mut io, None, &mut s, sn,
            )?));
            let mut h1 = histo_alloc(g, io.err, 100)?;
            let mut h2 = histo_alloc(g, io.err, 100)?;
            let mut hd = histo_alloc(g, io.err, 100)?;
            let mut m = mri_alloc(g, io.out, io.err, 100, 100, 1, MRI_FLOAT)?;
            o.i(i64::from(
                props11::compute_principal_curvature_distributions(
                    g, sg, &mut io, None, &mut s, &mut h1, &mut h2, &mut m,
                )?,
            ));
            o.i(i64::from(props11::compute_normal_dot_distribution(
                g, sg, &mut io, None, &mut s, &mut hd,
            )?));
            for h in [&h1, &h2, &hd] {
                o.f(h.bin_size);
                for b in 0..h.nbins.max(0) as usize {
                    put(&mut hb, h.bins[b]);
                    put(&mut hb, h.counts[b]);
                }
                flush(&mut hb, o);
            }
            for x in [m.vg.xsize, m.vg.ysize, m.xstart, m.ystart] {
                o.f(x);
            }
            for y in 0..100 {
                for x in 0..100 {
                    put(&mut hb, mri_get_vox_val(g, io.err, &m, x, y, 0, 0, 0)?);
                }
            }
            flush(&mut hb, o);
            for v in 0..s.nvertices.max(0) as usize {
                put(&mut hb, s.vertex(v).k1);
                put(&mut hb, s.vertex(v).k2);
            }
            flush(&mut hb, o);
            for v in 0..s.nvertices.max(0) as usize {
                let x = s.vertex(v);
                for f in [x.x, x.y, x.z, x.nx, x.ny, x.nz, x.area] {
                    put(&mut hb, f);
                }
            }
            flush(&mut hb, o);
            o.i(i64::from(vpos::read_canonical_coordinates(
                g, sg, &mut io, None, &mut sp, sn,
            )?));
            for k in 0..64i64 {
                let vno = (k * i64::from(sp.nvertices) / 64) as usize;
                let (x, y, z) = {
                    let v = sp.vertex(vno);
                    (v.x + 0.5, v.y, v.z)
                };
                let e = props11::sample_ashburner_triangle_energy(
                    g, &mut io, &mut sp, vno, 1.0, x, y, z,
                )?;
                put(&mut hb, e);
            }
            flush(&mut hb, o);
            props11::talairach_transform_in_place(g, &mut io, &mut s)?;
            for v in 0..s.nvertices.max(0) as usize {
                let x = s.vertex(v);
                for f in [x.x, x.y, x.z] {
                    put(&mut hb, f);
                }
            }
            flush(&mut hb, o);
            for x in [
                s.xlo, s.ylo, s.zlo, s.xhi, s.yhi, s.zhi, s.xctr, s.yctr, s.zctr,
            ] {
                o.f(x);
            }
        }
        "ann" => {
            // relay 36 of track D: `fssurfio.cpp`'s `flr ann` (a recorded annotation read, written
            // as an annotation file, a segmentation and GIFTI, read back)
            let mut s = surf(g, sg, &mut io, t.next())?;
            let af = t.next().to_owned();
            let td = tempfile::tempdir().expect("a work folder");
            let dir = td.path();
            let fnv = |b: &[u8], o: &mut Out| {
                let mut h: u64 = 0xcbf2_9ce4_8422_2325;
                for &c in b {
                    h = (h ^ u64::from(c)).wrapping_mul(0x0000_0100_0000_01b3);
                }
                o.s(&format!("{h:016x}"));
            };
            let ann_fnv = |s: &Mris, o: &mut Out| {
                let mut b = Vec::new();
                for v in 0..s.nvertices.max(0) as usize {
                    b.extend_from_slice(&s.vertex(v).annotation.to_le_bytes());
                }
                fnv(&b, o);
                let mut c = Vec::new();
                if let Some(ct) = &s.ct {
                    for e in &ct.entries {
                        let Some(e) = e else {
                            c.push(b'-');
                            continue;
                        };
                        c.extend_from_slice(&e.name);
                        for x in [e.ri, e.gi, e.bi, e.ai] {
                            c.extend_from_slice(&x.to_le_bytes());
                        }
                    }
                }
                fnv(&c, o);
            };
            let r = annot::read_annotation(g, sg, &mut io, None, &mut s, &af, -1, None)?;
            o.i(i64::from(r));
            ann_fnv(&s, o);
            for nm in ["./a.annot", "./s.mgz", "./g.gii"] {
                let r = annot::write_annotation(g, sg, &mut io, Some(dir), &mut s, nm, true)?;
                o.i(i64::from(r));
            }
            let mut files = Vec::new();
            list_files(dir, "", &mut files);
            files.sort();
            let slurp = |n: &str| std::fs::read(dir.join(n)).unwrap_or_default();
            for n in &files {
                o.h(Some(n.as_bytes()));
                let b = slurp(n);
                if n.ends_with(".gii") {
                    fnv(&gii_normal(&b), o);
                } else {
                    fnv(&b, o);
                }
            }
            o.i(i64::from(
                slurp("a.annot") == std::fs::read(&af).unwrap_or_default(),
            ));
            for n in &files {
                for v in 0..s.nvertices.max(0) as usize {
                    s.vertex_mut(v).annotation = 0;
                }
                let nm = format!("./{n}");
                let r = annot::read_annotation(g, sg, &mut io, Some(dir), &mut s, &nm, -1, None)?;
                o.i(i64::from(r));
                ann_fnv(&s, o);
            }
        }
        _ => panic!("flr op {op}"),
    }
    Ok(())
}
