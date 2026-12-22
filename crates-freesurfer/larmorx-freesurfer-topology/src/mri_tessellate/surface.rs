// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_tessellate`'s own tessellation (`mri_tessellate.cpp` 255-623): `make_surface` with
//! `add_face`, `add_vertex`, `facep`, `check_face`, and `write_binary_surface`.
//!
//! The grid of corners `(imnr, i, j)`, `0 <= imnr <= depth`, `0 <= i <= height`, `0 <= j <= width`,
//! is visited slice by slice, row by row; a corner is a vertex when one of the 12 voxel faces
//! around it separates a voxel of the label from one that is not (with `-a`, any two different
//! values); each such face, oriented from the voxel of the label, becomes a quadrangle whose four
//! corners are filled in as they are visited. A quadrangle is found again through two tables of the
//! current and previous slice (`face_index_table0` and `1`, kept as FreeSurfer keeps them: entries
//! of earlier slices are overwritten, never cleared). FreeSurfer allocates its lists at their limits
//! (`MAXFACES`, `MAXVERTICES`, 600 and 800 planes for tables that use 6 and one); the port's lists
//! grow with what they hold and its tables hold only the planes used. Each vertex's list of up to
//! nine faces is never written, so it is not kept.

use std::io::Write;

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, ERROR_NOMEMORY, Fatal};
use larmorx_freesurfer_core::matrix::{Matrix, matrix_multiply};
use larmorx_freesurfer_core::matrix_ops::matrix_print;
use larmorx_freesurfer_io::cfile::CFile;
use larmorx_freesurfer_io::fio::{fwrite_float, fwrite_int, fwrite3};
use larmorx_freesurfer_io::tags::{TAG_CMDLINE, TAG_OLD_SURF_GEOM, TAG_USEREALRAS, tag_write};
use larmorx_freesurfer_mri::mri::{MRI_UCHAR, Mri};
use larmorx_freesurfer_mri::vol_geom::{VolGeom, extract_i_to_r};
use larmorx_freesurfer_mri::voxel::mri_get_vox_val;
use larmorx_freesurfer_volume::coords::surface_ras_from_voxel;
use larmorx_freesurfer_volume::vgeom::{get_vol_geom, write_vol_geom};

/// The 12 voxel pairs around a corner `(imnr, i, j)` whose separating face makes it a vertex, in
/// `make_surface`'s order: offsets `(dz0, dy0, dx0, dz1, dy1, dx1)`.
const FACEP: [[i32; 6]; 12] = [
    [0, -1, -1, -1, -1, -1],
    [0, -1, 0, -1, -1, 0],
    [0, 0, 0, -1, 0, 0],
    [0, 0, -1, -1, 0, -1],
    [-1, 0, -1, -1, -1, -1],
    [-1, 0, 0, -1, -1, 0],
    [0, 0, 0, 0, -1, 0],
    [0, 0, -1, 0, -1, -1],
    [-1, -1, 0, -1, -1, -1],
    [-1, 0, 0, -1, 0, -1],
    [0, 0, 0, 0, 0, -1],
    [0, -1, 0, 0, -1, -1],
];

/// The 24 `check_face` calls of a vertex, in order: offsets `(dz0, dy0, dx0, dz1, dy1, dx1)`, the
/// face `f`, the corner `n` and the previous-slice flag.
const CHECK: [[i32; 9]; 24] = [
    [0, -1, -1, -1, -1, -1, 0, 2, 0],
    [0, -1, 0, -1, -1, 0, 0, 3, 0],
    [0, 0, 0, -1, 0, 0, 0, 0, 0],
    [0, 0, -1, -1, 0, -1, 0, 1, 0],
    [-1, 0, -1, -1, -1, -1, 2, 2, 1],
    [-1, 0, 0, -1, -1, 0, 2, 1, 1],
    [0, 0, 0, 0, -1, 0, 2, 0, 0],
    [0, 0, -1, 0, -1, -1, 2, 3, 0],
    [-1, -1, 0, -1, -1, -1, 4, 2, 1],
    [-1, 0, 0, -1, 0, -1, 4, 3, 1],
    [0, 0, 0, 0, 0, -1, 4, 0, 0],
    [0, -1, 0, 0, -1, -1, 4, 1, 0],
    [-1, -1, -1, 0, -1, -1, 1, 2, 1],
    [-1, -1, 0, 0, -1, 0, 1, 1, 1],
    [-1, 0, 0, 0, 0, 0, 1, 0, 1],
    [-1, 0, -1, 0, 0, -1, 1, 3, 1],
    [-1, -1, -1, -1, 0, -1, 3, 2, 1],
    [-1, -1, 0, -1, 0, 0, 3, 3, 1],
    [0, -1, 0, 0, 0, 0, 3, 0, 0],
    [0, -1, -1, 0, 0, -1, 3, 1, 0],
    [-1, -1, -1, -1, -1, 0, 5, 2, 1],
    [-1, 0, -1, -1, 0, 0, 5, 1, 1],
    [0, 0, -1, 0, 0, 0, 5, 0, 0],
    [0, -1, -1, 0, -1, 0, 5, 3, 0],
];

/// A vertex: its corner (`imnr`, `i`, `j`: slice, row, column).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Corner {
    pub imnr: i32,
    pub i: i32,
    pub j: i32,
}

/// The tessellation `make_surface` builds: the vertices in the order they were found and each
/// quadrangle's four vertex numbers.
#[derive(Debug, Default)]
pub struct Tessellation {
    pub vertices: Vec<Corner>,
    pub faces: Vec<[i32; 4]>,
}

/// The settings `make_surface` reads: the label, `-a`, and the limits (`MAXVERTICES`, `MAXFACES`).
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub value: i32,
    pub all_flag: bool,
    pub max_vertices: i64,
    pub max_faces: i64,
}

/// The voxels as `MRIvox` reads them: the bytes of frame 0, `width` the fastest.
struct Vox<'a> {
    bytes: &'a [u8],
    width: i32,
    height: i32,
    depth: i32,
}

impl Vox<'_> {
    #[inline(always)]
    fn inside(&self, im: i32, i: i32, j: i32) -> bool {
        im >= 0 && im < self.depth && i >= 0 && i < self.height && j >= 0 && j < self.width
    }

    /// `MRIvox(mri, j, i, im)` of a voxel inside.
    #[inline(always)]
    fn at(&self, im: i32, i: i32, j: i32) -> i32 {
        let k =
            (im as usize * self.height as usize + i as usize) * self.width as usize + j as usize;
        i32::from(self.bytes[k])
    }
}

/// `facep(mri, im0, i0, j0, im1, i1, j1)`: both voxels inside, their values different, and one of
/// them the label (or `-a`).
#[inline(always)]
fn facep(v: &Vox, lim: &Limits, p: [i32; 6]) -> bool {
    if !(v.inside(p[0], p[1], p[2]) && v.inside(p[3], p[4], p[5])) {
        return false;
    }
    let (a, b) = (v.at(p[0], p[1], p[2]), v.at(p[3], p[4], p[5]));
    a != b && (a == lim.value || b == lim.value || lim.all_flag)
}

/// A necessary condition for the corner `(imnr, i, j)` to be a vertex, read from the (up to) eight
/// voxels around it: one of them the label (with `-a`: two of them different), since every face of
/// `facep` joins two of them and needs one of the label (or two different values). Most corners
/// fail it, so the twelve exact tests run only near the surface (the port's own speed-up; the
/// vertices are the same).
#[inline(always)]
fn may_be_vertex(v: &Vox, lim: &Limits, imnr: i32, i: i32, j: i32) -> bool {
    let (z0, z1) = ((imnr - 1).max(0), imnr.min(v.depth - 1));
    let (y0, y1) = ((i - 1).max(0), i.min(v.height - 1));
    let (x0, x1) = ((j - 1).max(0), j.min(v.width - 1));
    if z0 > z1 || y0 > y1 || x0 > x1 {
        return false;
    }
    let first = v.at(z0, y0, x0);
    for z in z0..=z1 {
        for y in y0..=y1 {
            for x in x0..=x1 {
                let a = v.at(z, y, x);
                if (lim.all_flag && a != first) || (!lim.all_flag && a == lim.value) {
                    return true;
                }
            }
        }
    }
    false
}

/// The state of `make_surface`: the lists and the two face tables (6 planes each).
struct State<'a> {
    v: Vox<'a>,
    lim: Limits,
    t: Tessellation,
    table0: Vec<i32>,
    table1: Vec<i32>,
}

impl State<'_> {
    /// `add_face(mri, imnr, i, j, f, prev_flag)`: the quadrangle of face `f` of voxel
    /// `(imnr, i, j)`, its number in the table of its slice; FreeSurfer ends the program at
    /// `MAXFACES - 1` quadrangles.
    fn add_face(
        &mut self,
        g: &mut Globals,
        err: &mut dyn Write,
        i: i32,
        j: i32,
        f: i32,
        prev_flag: bool,
    ) -> Result<(), Fatal> {
        let index = self.t.faces.len() as i64;
        if index >= self.lim.max_faces.wrapping_sub(1) {
            log::error_exit(
                g,
                err,
                ERROR_NOMEMORY,
                &format!(
                    "{}: max faces {} exceeded",
                    g.progname, self.lim.max_faces as i32
                ),
            )?;
        }
        let pack = self.pack(f, i, j);
        if prev_flag {
            self.table0[pack] = index as i32;
        } else {
            self.table1[pack] = index as i32;
        }
        self.t.faces.push([0; 4]);
        Ok(())
    }

    #[inline(always)]
    fn pack(&self, f: i32, i: i32, j: i32) -> usize {
        ((f as usize * self.v.height as usize) + i as usize) * self.v.width as usize + j as usize
    }

    /// `add_vertex(mri, imnr, i, j)`: a new vertex; FreeSurfer ends the program at
    /// `MAXVERTICES - 1` vertices.
    fn add_vertex(
        &mut self,
        g: &mut Globals,
        err: &mut dyn Write,
        c: Corner,
    ) -> Result<i32, Fatal> {
        let index = self.t.vertices.len() as i64;
        if index >= self.lim.max_vertices.wrapping_sub(1) {
            log::error_exit(
                g,
                err,
                ERROR_NOMEMORY,
                &format!(
                    "{}: max vertices {} exceeded",
                    g.progname, self.lim.max_vertices as i32
                ),
            )?;
        }
        self.t.vertices.push(c);
        Ok(index as i32)
    }

    /// `check_face(mri, im0, i0, j0, im1, i1, j1, f, n, v_ind, prev_flag)`: when the face between
    /// the two voxels is one (oriented from the label's voxel; with `-a` any change of value), the
    /// corner `n` of its quadrangle is the vertex `v_ind` (the quadrangle made at its corner 0).
    #[allow(clippy::too_many_arguments)]
    fn check_face(
        &mut self,
        g: &mut Globals,
        err: &mut dyn Write,
        p: [i32; 6],
        f: i32,
        n: usize,
        v_ind: i32,
        prev_flag: bool,
    ) -> Result<(), Fatal> {
        if !(self.v.inside(p[0], p[1], p[2]) && self.v.inside(p[3], p[4], p[5])) {
            return Ok(());
        }
        let (a, b) = (self.v.at(p[0], p[1], p[2]), self.v.at(p[3], p[4], p[5]));
        let value = self.lim.value;
        if !((self.lim.all_flag && a != b) || (a == value && b != value)) {
            return Ok(());
        }
        if n == 0 {
            self.add_face(g, err, p[1], p[2], f, prev_flag)?;
        }
        let pack = self.pack(f, p[1], p[2]);
        let f_ind = if prev_flag {
            self.table0[pack]
        } else {
            self.table1[pack]
        };
        // a table entry of a quadrangle not made yet (never met: the same condition makes it at its
        // corner 0, visited first) would name memory FreeSurfer never writes out
        if let Some(q) = self.t.faces.get_mut(f_ind as usize) {
            q[n] = v_ind;
        }
        Ok(())
    }
}

/// `make_surface(mri)`: the vertices and quadrangles of the label's surface; every 10 slices once
/// any exist, `slice <imnr>: <nv> vertices, <nf> faces` on standard output. `mri` is of bytes
/// (`read_images` changes it).
pub fn make_surface(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    mri: &Mri,
    lim: Limits,
) -> Result<Tessellation, Fatal> {
    let (xnum, ynum, numimg) = (mri.vg.width, mri.vg.height, mri.vg.depth);
    let plane = xnum.max(0) as usize * ynum.max(0) as usize;
    let n = plane * numimg.max(0) as usize;
    let bytes: Vec<u8>;
    let chunk: &[u8] = if mri.mtype == MRI_UCHAR
        && let Some(c) = mri.chunk.as_ref()
        && c.len() >= n
        && mri.vox_per_row as usize == xnum as usize
        && mri.vox_per_slice as usize == plane
    {
        &c[..n]
    } else {
        // MRIvox of a byte volume held otherwise: its voxels read one by one
        let mut b = Vec::with_capacity(n);
        for z in 0..numimg {
            for y in 0..ynum {
                for x in 0..xnum {
                    b.push(mri_get_vox_val(g, err, mri, x, y, z, 0, 0)? as u8);
                }
            }
        }
        bytes = b;
        &bytes
    };
    let mut s = State {
        v: Vox {
            bytes: chunk,
            width: xnum,
            height: ynum,
            depth: numimg,
        },
        lim,
        t: Tessellation::default(),
        table0: vec![0; 6 * plane],
        table1: vec![0; 6 * plane],
    };
    for imnr in 0..=numimg {
        if (!s.t.vertices.is_empty() || !s.t.faces.is_empty()) && imnr % 10 == 0 {
            let _ = writeln!(
                out,
                "slice {imnr}: {} vertices, {} faces",
                s.t.vertices.len(),
                s.t.faces.len()
            );
        }
        for i in 0..=ynum {
            for j in 0..=xnum {
                if !may_be_vertex(&s.v, &s.lim, imnr, i, j) {
                    continue;
                }
                let hit = FACEP.iter().any(|d| {
                    facep(
                        &s.v,
                        &s.lim,
                        [
                            imnr + d[0],
                            i + d[1],
                            j + d[2],
                            imnr + d[3],
                            i + d[4],
                            j + d[5],
                        ],
                    )
                });
                if !hit {
                    continue;
                }
                let v_ind = s.add_vertex(g, err, Corner { imnr, i, j })?;
                for c in &CHECK {
                    let p = [
                        imnr + c[0],
                        i + c[1],
                        j + c[2],
                        imnr + c[3],
                        i + c[4],
                        j + c[5],
                    ];
                    s.check_face(g, err, p, c[6], c[7] as usize, v_ind, c[8] != 0)?;
                }
            }
        }
        s.table0.copy_from_slice(&s.table1);
    }
    Ok(s.t)
}

/// `write_binary_surface(fname, mri, cmdline)`: the quadrangle file of floats (`-3` as its magic
/// number in three bytes, the counts, each vertex's `(j, i, imnr) - 0.5` through the volume's
/// tkregister vox2ras, or with `real_ras` its scanner vox2ras, as big-endian floats, each
/// quadrangle's four vertex numbers in three bytes), then the tags: `TAG_USEREALRAS` (0 or 1, the
/// host's byte order), the volume's geometry after `TAG_OLD_SURF_GEOM` (not with `real_ras`) and
/// the command line. The file that cannot be made ends the program (`ERROR_BADPARM`).
#[allow(clippy::too_many_arguments)]
pub fn write_binary_surface(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    dir: Option<&std::path::Path>,
    fname: &str,
    mri: &mut Mri,
    t: &Tessellation,
    real_ras: bool,
    cmdline: &str,
) -> Result<(), Fatal> {
    if real_ras {
        let _ = writeln!(out, "using real RAS to save vertex points...");
    } else {
        let _ = writeln!(
            out,
            "using the conformed surface RAS to save vertex points..."
        );
    }
    let opened = CFile::open(dir, fname, "w");
    let mut fp = match opened {
        Ok(fp) => fp,
        Err(e) => {
            g.errno = e;
            log::error_exit(
                g,
                err,
                ERROR_BADPARM,
                &format!("{}: could not write a file {fname}", g.progname),
            )?;
            unreachable!("ErrorExit ends the program")
        }
    };
    let _ = writeln!(out, "writing {fname}");
    fwrite3(&mut fp, -3);
    fwrite3(&mut fp, t.vertices.len() as i32);
    fwrite3(&mut fp, t.faces.len() as i32);
    let m = if real_ras {
        extract_i_to_r(g, out, err, &mri.vg)?
    } else {
        surface_ras_from_voxel(g, out, err, &mut mri.vg)?
    };
    let _ = writeln!(out, "using vox2ras matrix:");
    let mut so = Vec::new();
    matrix_print(g, Some(&mut so), out, err, Some(&m), 5);
    let _ = out.write_all(&so);
    // `MatrixPrint`'s `fflush(stdout)` comes after the matrix it printed
    let _ = out.flush();
    let mut vv = Matrix::real(4, 1);
    let mut vw = Matrix::real(4, 1);
    for c in &t.vertices {
        vv.set_relt(1, 1, (f64::from(c.j) - 0.5) as f32);
        vv.set_relt(2, 1, (f64::from(c.i) - 0.5) as f32);
        vv.set_relt(3, 1, (f64::from(c.imnr) - 0.5) as f32);
        vv.set_relt(4, 1, 1.0);
        matrix_multiply(g, out, err, Some(&m), Some(&vv), Some(&mut vw))?;
        for r in 1..=3 {
            fwrite_float(&mut fp, vw.relt(r, 1));
        }
    }
    for q in &t.faces {
        for &v in q {
            fwrite3(&mut fp, v);
        }
    }
    let use_real_ras = i32::from(real_ras);
    tag_write(
        g,
        &mut fp,
        TAG_USEREALRAS,
        &use_real_ras.to_le_bytes(),
        std::mem::size_of::<i32>() as i64,
    );
    if !real_ras {
        fwrite_int(&mut fp, TAG_OLD_SURF_GEOM);
        let mut vg = VolGeom::default();
        get_vol_geom(&mri.vg, &mut vg);
        write_vol_geom(&mut fp, &vg);
    }
    let mut line = cmdline.as_bytes().to_vec();
    line.push(0);
    let len = line.len() as i64;
    tag_write(g, &mut fp, TAG_CMDLINE, &line, len);
    fp.close();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The 24 `check_face` calls name each face and corner once, and each call's voxel pair is one
    /// of `facep`'s 12 (in either order).
    #[test]
    fn the_tables_cover_every_face_corner_once() {
        let mut seen = std::collections::HashSet::new();
        for c in &CHECK {
            assert!(seen.insert((c[6], c[7])), "{c:?}");
        }
        assert_eq!(seen.len(), 24);
        // every check_face's voxel pair is one of facep's pairs (either order)
        for c in &CHECK {
            let a = [c[0], c[1], c[2], c[3], c[4], c[5]];
            let b = [c[3], c[4], c[5], c[0], c[1], c[2]];
            assert!(FACEP.contains(&a) || FACEP.contains(&b), "{c:?}");
        }
    }
}
