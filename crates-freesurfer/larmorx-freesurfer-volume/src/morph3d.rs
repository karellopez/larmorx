// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The old 3D morph (`utils/mrimorph.cpp`, `include/mrimorph.h`; relay 8 of track G, for `mri_fill
//! -atlas`): a grid of nodes with one spacing, each with the place in the reference (the atlas)
//! its voxel of the input goes to. The file (`<atlas>.m3d`) read ([`read_small`]:
//! `MRI3DreadSmall`), written ([`write`]: `MRI3Dwrite`), and an atlas volume brought into the
//! input's space by it ([`apply_inverse`]: `MRIapplyInverse3DMorph`, with `MRIsample3Dmorph`).
//!
//! The file, big-endian: the magic number `0xabcdef42`, the version (1), the grid's width, height
//! and depth (`int`s), the spacing in mm (`float`), 256 unused bytes, then x, y and z (`float`s)
//! of each node, the width outermost and the depth innermost.
//!
//! FreeSurfer 8.2.0 ships no such file and has no program that makes one (`MRI3Dmorph`'s program
//! is gone): the replica reads what the writer writes.
//!
//! Defects: FS-2070 (a file that ends early or a grid without nodes).

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::FS_2070;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{
    self, ERROR_BADFILE, ERROR_NOFILE, ERROR_NOMEMORY, ERROR_UNSUPPORTED, Fatal,
};
use larmorx_freesurfer_core::team;
use larmorx_freesurfer_io::cfile::CFile;
use larmorx_freesurfer_io::fio::{fread_float, fread_int, fwrite_float, fwrite_int};
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_UCHAR, Mri};

use crate::arith::mri_clone;
use crate::sample::{VolumeSampler, sample_volume};

/// `M3D_MAGIC` (`include/mrimorph.h`) and `M3D_VERSION` (`utils/mrimorph.cpp` 497).
pub const M3D_MAGIC: u32 = 0xabcd_ef42;
const M3D_VERSION: i32 = 1;
/// `UNUSED_SPACE_SIZE`: the header's bytes kept for later.
const UNUSED: usize = 256;
/// Linux's `ENOMEM`.
const ENOMEM: i32 = 12;
/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;

/// `MORPH_3D`'s grid.
pub struct Morph3d {
    pub node_spacing: f32,
    pub width: i32,
    pub height: i32,
    pub depth: i32,
    /// The nodes, the width innermost (the file has it outermost): a row of voxels stays in one
    /// row of nodes.
    pub nodes: Vec<[f32; 3]>,
}

impl Morph3d {
    #[inline]
    fn at(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.height as usize + y) * self.width as usize + x
    }
}

/// FS-2070's notice.
fn cut_short(g: &mut Globals, what: &str) {
    g.notices.add(
        &FS_2070,
        format!("{what}: FreeSurfer goes on with memory it never read, or crashes"),
    );
}

/// `MRI3DreadSmall(fname)`: the morph, or `None` after its message (the file does not open, or does
/// not start with the magic number). A relative name starts in `dir`.
///
/// FS-2070: a grid without nodes or a file with fewer nodes than its header says. By default a
/// message and `None`; with `reproduce` FreeSurfer's end (its message for a width below 0; an empty
/// grid, whose first use crashes: [`apply_inverse`]) or, for a file that ends early, its message
/// per missing number, each the last number read with its bytes reversed again, as FreeSurfer's
/// buffer holds it.
pub fn read_small(
    g: &mut Globals,
    err: &mut dyn Write,
    dir: Option<&Path>,
    fname: &str,
) -> Result<Option<Morph3d>, Fatal> {
    let mut fp = match CFile::open(dir, fname, "rb") {
        Ok(f) => f,
        Err(e) => {
            g.errno = e;
            log::error_printf(
                g,
                err,
                ERROR_NOFILE,
                &format!("MRI3DreadSmall: could not open file {fname}"),
            );
            return Ok(None);
        }
    };
    if fread_int(g, &mut fp) as u32 != M3D_MAGIC {
        log::error_printf(
            g,
            err,
            ERROR_BADFILE,
            &format!("file {fname} not an old 3d morph file.\nTry a new 3d morph read routine.\n"),
        );
        return Ok(None);
    }
    let _version = fread_int(g, &mut fp);
    let [width, height, depth] = std::array::from_fn(|_| fread_int(g, &mut fp));
    let node_spacing = fread_float(g, err, &mut fp);
    let mut unused = [0u8; UNUSED];
    fp.read_bytes(&mut unused);
    let refused = |err: &mut dyn Write, why: &str| {
        let _ = writeln!(err, "MRI3DreadSmall: {fname}: {why}");
    };
    if width < 1 || height < 1 || depth < 1 {
        cut_short(
            g,
            &format!("a 3D morph of {width} x {height} x {depth} nodes"),
        );
        if g.notices.reproduce() {
            if width < 0 {
                // `calloc` of a size no memory has
                g.errno = ENOMEM;
                log::error_exit(
                    g,
                    err,
                    ERROR_NOMEMORY,
                    "m3dalloc: could not allocate node width",
                )?;
            }
            return Ok(Some(Morph3d {
                node_spacing,
                width,
                height,
                depth,
                nodes: Vec::new(),
            }));
        }
        refused(err, &format!("{width} x {height} x {depth} nodes"));
        return Ok(None);
    }
    let (w, h, d) = (width as usize, height as usize, depth as usize);
    // the numbers the file still holds, read a piece at a time (never more than the file gives)
    let want = w as u128 * h as u128 * d as u128 * 12;
    let mut bytes: Vec<u8> = Vec::new();
    let mut piece = vec![0u8; 1 << 20];
    while (bytes.len() as u128) < want {
        let n = (want - bytes.len() as u128).min(piece.len() as u128) as usize;
        let got = fp.read_bytes(&mut piece[..n]);
        bytes.extend_from_slice(&piece[..got]);
        if got < n {
            break;
        }
    }
    if (bytes.len() as u128) < want {
        let nodes = bytes.len() / 12;
        cut_short(
            g,
            &format!("a 3D morph of {width} x {height} x {depth} nodes whose file holds {nodes}"),
        );
        // a grid far larger than its file has no numbers to go on with, in both modes
        if !g.notices.reproduce() || want > 1 << 32 {
            refused(
                err,
                &format!("the file ends after {nodes} of its {width} x {height} x {depth} nodes"),
            );
            return Ok(None);
        }
        // `freadFloat`: a read that gives fewer than four bytes leaves the buffer's others, which
        // hold the number before in the machine's order; then the bytes are reversed again
        let whole = bytes.len() / 4 * 4;
        let mut buf: [u8; 4] = match whole.checked_sub(4) {
            Some(k) => std::array::from_fn(|i| bytes[k + 3 - i]),
            None => {
                let s = node_spacing.to_bits().to_le_bytes();
                [s[0], s[1], s[2], s[3]]
            }
        };
        for (i, b) in bytes[whole..].iter().enumerate() {
            buf[i] = *b;
        }
        bytes.truncate(whole);
        while (bytes.len() as u128) < want {
            log::error_printf(g, err, ERROR_BADFILE, "freadFloat: fread failed");
            bytes.extend_from_slice(&buf);
            buf.reverse();
        }
    }
    let mut m3d = Morph3d {
        node_spacing,
        width,
        height,
        depth,
        nodes: vec![[0.0; 3]; w * h * d],
    };
    // each number's bits, moved without a conversion
    let mut p = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_bits(u32::from_be_bytes(*b)));
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                let i = m3d.at(x, y, z);
                for v in &mut m3d.nodes[i] {
                    *v = p.next().expect("twelve bytes a node");
                }
            }
        }
    }
    Ok(Some(m3d))
}

/// `MRI3Dwrite(m3d, fname)`: the file [`read_small`] reads; `false` after its message when it does
/// not open or a number is not written.
pub fn write(
    g: &mut Globals,
    err: &mut dyn Write,
    dir: Option<&Path>,
    m3d: &Morph3d,
    fname: &str,
) -> bool {
    let mut fp = match CFile::open(dir, fname, "wb") {
        Ok(f) => f,
        Err(e) => {
            g.errno = e;
            log::error_printf(
                g,
                err,
                ERROR_NOFILE,
                &format!("mris3Dwrite: could not open file {fname}"),
            );
            return false;
        }
    };
    let mut ok = true;
    for i in [
        M3D_MAGIC as i32,
        M3D_VERSION,
        m3d.width,
        m3d.height,
        m3d.depth,
    ] {
        ok &= fwrite_int(&mut fp, i) == 1;
    }
    ok &= fwrite_float(&mut fp, m3d.node_spacing) == 1;
    ok &= fp.put_bytes(&[0u8; UNUSED]);
    for x in 0..m3d.width as usize {
        for y in 0..m3d.height as usize {
            for z in 0..m3d.depth as usize {
                for v in m3d.nodes[m3d.at(x, y, z)] {
                    ok &= fwrite_float(&mut fp, v) == 1;
                }
            }
        }
    }
    ok &= fp.close() == 0;
    if !ok {
        log::error_printf(g, err, ERROR_BADFILE, "m3dwrite: fwrite failed");
    }
    ok
}

/// One axis of `MRIsample3Dmorph` at voxel `i`: the two nodes and their weights' distances (`xm`,
/// `xp`, `xmd`, `xpd`).
#[derive(Clone, Copy)]
struct Step {
    m: usize,
    p: usize,
    md: f32,
    pd: f32,
}

/// `MRIsample3Dmorph`'s arithmetic on one axis: the voxel's place `i * thick` in nodes, held in the
/// grid (at or past the end: the last node; below 0: the first), its `int` and what is left.
fn axis(n: i32, thick: f32, spacing: f32, nodes: i32) -> Vec<Step> {
    (0..n)
        .map(|i| {
            let mut v = i as f32 * thick;
            v /= spacing;
            if v >= nodes as f32 {
                v = (f64::from(nodes) - 1.0) as f32;
            }
            if v < 0.0 {
                v = 0.0;
            }
            // `(int) v`: a number in [0, nodes) or NaN (`cvttss2si` gives INT_MIN, `MAX` then 0)
            let m = if v.is_nan() { 0 } else { v as i32 };
            let p = (nodes - 1).min(m + 1);
            let md = v - m as f32;
            Step {
                m: m as usize,
                p: p as usize,
                md,
                pd: 1.0 - md,
            }
        })
        .collect()
}

/// `MRIapplyInverse3DMorph(mri_ref, m3d, NULL)`: a volume like `mri_ref` whose voxel `(x, y, z)` is
/// `mri_ref`'s trilinear sample at the place the morph gives for it, 0 where that place is outside
/// (x or y at or below -1, z at or below 0, or at or past the extent). `None` after the message
/// `MRIinverse3DMorph: unsupported volume type <t>` for another type than bytes or `float`s.
///
/// FreeSurfer's loop runs on one thread; the slices here are shared out among `g.threads`
/// threads, each voxel by itself: the same volume for any count.
pub fn apply_inverse(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    mri_ref: &Mri,
    m3d: &Morph3d,
) -> Result<Option<Mri>, Fatal> {
    let mut dst = mri_clone(g, out, err, mri_ref, None)?.unwrap_new();
    if !matches!(mri_ref.mtype, MRI_UCHAR | MRI_FLOAT) {
        log::error_printf(
            g,
            err,
            ERROR_UNSUPPORTED,
            &format!(
                "MRIinverse3DMorph: unsupported volume type {}",
                mri_ref.mtype
            ),
        );
        return Ok(None);
    }
    let (w, h, d) = (mri_ref.vg.width, mri_ref.vg.height, mri_ref.vg.depth);
    if m3d.nodes.is_empty() {
        // FS-2070, noted by [`read_small`]: a node that is not there
        return Err(Fatal::Exit(SEGFAULT));
    }
    let thick = mri_ref.thick;
    let along = |n: i32, nodes: i32| axis(n, thick, m3d.node_spacing, nodes);
    let (ax, ay, az) = (
        along(w, m3d.width),
        along(h, m3d.height),
        along(d, m3d.depth),
    );
    // where voxel (x, y, z) goes, in voxels of the reference; `None` outside
    let place = |x: usize, y: usize, z: usize| -> Option<[f64; 3]> {
        let (sx, sy, sz) = (ax[x], ay[y], az[z]);
        let wt = [
            sx.pd * sy.pd * sz.pd,
            sx.pd * sy.pd * sz.md,
            sx.pd * sy.md * sz.pd,
            sx.pd * sy.md * sz.md,
            sx.md * sy.pd * sz.pd,
            sx.md * sy.pd * sz.md,
            sx.md * sy.md * sz.pd,
            sx.md * sy.md * sz.md,
        ];
        let n = [
            &m3d.nodes[m3d.at(sx.m, sy.m, sz.m)],
            &m3d.nodes[m3d.at(sx.m, sy.m, sz.p)],
            &m3d.nodes[m3d.at(sx.m, sy.p, sz.m)],
            &m3d.nodes[m3d.at(sx.m, sy.p, sz.p)],
            &m3d.nodes[m3d.at(sx.p, sy.m, sz.m)],
            &m3d.nodes[m3d.at(sx.p, sy.m, sz.p)],
            &m3d.nodes[m3d.at(sx.p, sy.p, sz.m)],
            &m3d.nodes[m3d.at(sx.p, sy.p, sz.p)],
        ];
        let v: [f32; 3] = std::array::from_fn(|c| {
            let mut s = wt[0] * n[0][c];
            for k in 1..8 {
                s += wt[k] * n[k][c];
            }
            s / thick
        });
        (v[0] > -1.0
            && v[1] > -1.0
            && v[2] > 0.0
            && v[0] < w as f32
            && v[1] < h as f32
            && v[2] < d as f32)
            .then(|| v.map(f64::from))
    };
    let row = dst.vox_per_row as usize * dst.bytes_per_vox;
    let slice = row * h.max(0) as usize;
    let size = dst.bytes_per_vox;
    let float = mri_ref.mtype == MRI_FLOAT;
    let store = |cell: &mut [u8], val: f64| {
        if float {
            cell.copy_from_slice(&(val as f32).to_ne_bytes());
        } else {
            // a sample of bytes lies in [0, 255]
            cell[0] = val as i32 as u8;
        }
    };
    let Some(chunk) = dst.chunk.as_mut().filter(|_| slice > 0) else {
        return Ok(Some(dst));
    };
    if let Some(s) = VolumeSampler::new(mri_ref) {
        let parts: Vec<(usize, &mut [u8])> = chunk
            .chunks_mut(slice)
            .take(d.max(0) as usize)
            .enumerate()
            .collect();
        team::run(g.threads, parts, |(z, part)| {
            for y in 0..h as usize {
                for x in 0..w as usize {
                    let val = place(x, y, z).map_or(0.0, |[a, b, c]| {
                        s.try_sample(mri_ref, a, b, c, 0)
                            .expect("a place in the volume is sampled straight")
                    });
                    let o = y * row + x * size;
                    store(&mut part[o..o + size], val);
                }
            }
        });
    } else {
        for z in 0..d as usize {
            for y in 0..h as usize {
                for x in 0..w as usize {
                    let mut val = 0.0;
                    if let Some([a, b, c]) = place(x, y, z) {
                        sample_volume(g, err, mri_ref, a, b, c, &mut val);
                    }
                    let o = z * slice + y * row + x * size;
                    store(&mut chunk[o..o + size], val);
                }
            }
        }
    }
    Ok(Some(dst))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grid_is_held_at_its_ends() {
        // 4 nodes 2 mm apart, voxels of 1 mm: node 1.5 at voxel 3, the last node from voxel 6 on
        let a = axis(10, 1.0, 2.0, 4);
        assert_eq!((a[3].m, a[3].p, a[3].md, a[3].pd), (1, 2, 0.5, 0.5));
        assert_eq!((a[7].m, a[7].p, a[7].md), (3, 3, 0.5));
        assert_eq!((a[8].m, a[8].p, a[8].md), (3, 3, 0.0));
        assert_eq!((a[9].m, a[9].p, a[9].md), (3, 3, 0.0));
    }
}
