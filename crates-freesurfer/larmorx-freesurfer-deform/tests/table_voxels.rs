// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The placement's time step with a table of faces whose voxels are not 1 mm wide (`mris_expand`:
//! as wide as the vertices are apart): every vertex at once and one after the other must give the
//! same, on a flat sheet too, where FreeSurfer's test says that triangles meet which do not touch
//! (`validation/investigations/freesurfer-tritri-apart/`) and only the table's voxels decide whether
//! it was asked.

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_deform::asynch::{Motion, Stepper};
use larmorx_freesurfer_deform::layout::Layout;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::readwrite;

/// Marsaglia's xorshift: numbers of -1 to 1 in steps of 1/64.
struct Draw(u64);

impl Draw {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 33) % 129) as f32 / 64.0 - 1.0
    }
}

/// A sheet of `n` x `n` vertices `apart` mm apart in a tilted plane, its triangles uneven, `rough`
/// mm out of the plane.
fn sheet(n: usize, apart: f32, rough: f32) -> Vec<u8> {
    let mut r = Draw(0x2545_f491_4f6c_dd1d);
    // (two axes at right angles, in fractions a float holds nearly)
    let (e, g, up) = (
        [0.6f32, 0.64, 0.48],
        [-0.8f32, 0.48, 0.36],
        [0.0f32, -0.6, 0.8],
    );
    let mut b = vec![0xff, 0xff, 0xfe];
    b.extend_from_slice(b"created by a test on Wed Dec 23 10:00:00 2026\n\n");
    let faces = 2 * (n - 1) * (n - 1);
    b.extend_from_slice(&((n * n) as i32).to_be_bytes());
    b.extend_from_slice(&(faces as i32).to_be_bytes());
    for i in 0..n {
        for j in 0..n {
            let x = apart * (i as f32 + 0.3 * r.next());
            let y = apart * (j as f32 + 0.3 * r.next());
            let z = rough * r.next();
            for k in 0..3 {
                let c = 7.3 + x * e[k] + y * g[k] + z * up[k];
                b.extend_from_slice(&c.to_be_bytes());
            }
        }
    }
    for i in 0..n - 1 {
        for j in 0..n - 1 {
            let a = (i * n + j) as i32;
            let d = n as i32;
            for f in [[a, a + d, a + 1], [a + 1, a + d, a + d + 1]] {
                b.extend(f.iter().flat_map(|v| v.to_be_bytes()));
            }
        }
    }
    b
}

/// Where a step within the plane takes the sheet's vertices, and how many it refuses.
fn step(dir: &std::path::Path, res: f32, slow: bool, threads: usize) -> (Vec<[u32; 3]>, u64) {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    g.threads = threads;
    let env = Environment::default();
    let (mut out, mut err) = (std::io::sink(), std::io::sink());
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        env: &env,
    };
    let mut sg = SurfGlobals::default();
    let mut mris = readwrite::read(&mut g, &mut sg, &mut io, Some(dir), "lh.sheet", true)
        .ok()
        .flatten()
        .expect("a surface");
    let mut r = Draw(0x9e37_79b9_7f4a_7c15);
    for v in 0..mris.nvertices as usize {
        let v = mris.vertex_mut(v);
        let (a, b) = (r.next(), r.next());
        (v.dx, v.dy, v.dz) = (0.6 * a - 0.8 * b, 0.64 * a + 0.48 * b, 0.48 * a + 0.36 * b);
        (v.odx, v.ody, v.odz) = (0.0, 0.0, 0.0);
        v.cropped = 0;
    }
    let lay = Layout::of(&mris).expect("the surface's lists");
    let mut m = Motion::of(&mris, &lay);
    let mut s = Stepper::new(slow);
    s.set_resolution(res);
    for _ in 0..3 {
        s.begin();
        s.step(&mut g, &mut io, &mut mris, &lay, &mut m, 0.0, 0.05, 0.1)
            .expect("a step");
    }
    let at = lay.at.iter().map(|&i| m.pos[i as usize].map(f32::to_bits));
    (at.collect(), s.counts.filled)
}

#[test]
fn a_flat_sheet_moves_the_same_whatever_the_table_s_voxels() {
    let dir = tempfile::tempdir().expect("a folder");
    let mut refused = 0;
    for (apart, rough) in [(0.8f32, 0.0f32), (0.8, 2e-6), (2.5, 0.0), (2.5, 2e-6)] {
        std::fs::write(dir.path().join("lh.sheet"), sheet(48, apart, rough)).expect("a file");
        for res in [0.7f32, 1.0, 1.7, 3.0] {
            let (want, n) = step(dir.path(), res, true, 1);
            refused += n;
            for threads in [1, 4] {
                let (got, m) = step(dir.path(), res, false, threads);
                let other = got.iter().zip(&want).filter(|(a, b)| a != b).count();
                assert_eq!(
                    (other, m),
                    (0, n),
                    "{apart} mm, {rough} mm rough, voxels of {res} mm, {threads} threads"
                );
            }
        }
    }
    assert!(refused > 0, "no vertex refused: the sheet tests nothing");
}
