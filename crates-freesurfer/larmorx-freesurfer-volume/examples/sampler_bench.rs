// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRIsampleVolumeFrame` timed on a seeded volume (relay 60 of track C): the port's general
//! sampler ([`sample_volume_frame_general`]) and its [`VolumeSampler`], against FreeSurfer's own
//! (`validation/probes/fs-sampler/fssample.cpp`, the same volume and points):
//! `sampler_bench <uchar|short|int|float> <n> <samples> <rounds> [random|grid]` prints, per round,
//! the seconds and the FNV-1a hash of the values' bits of each (`grid`: every voxel moved by a
//! small rotation about z and a shift, as fssample's).

use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_INT, MRI_SHORT, MRI_UCHAR, mri_alloc_sequence};
use larmorx_freesurfer_volume::sample::{VolumeSampler, sample_volume_frame_general};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let name = a.get(1).map(String::as_str).unwrap_or("float");
    let ty = match name {
        "uchar" => MRI_UCHAR,
        "short" => MRI_SHORT,
        "int" => MRI_INT,
        _ => MRI_FLOAT,
    };
    let n: i32 = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(256);
    let ns: usize = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(1 << 24);
    let rounds: usize = a.get(4).and_then(|v| v.parse().ok()).unwrap_or(3);
    let grid = a.get(5).is_some_and(|v| v == "grid");
    let order = if grid { "grid" } else { "random" };
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut m = mri_alloc_sequence(&mut g, &mut out, &mut err, n, n, n, ty, 1).expect("a volume");
    let mut st: u64 = 0x5a3e1;
    let mut next = move || {
        st = st
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        st >> 11
    };
    // the voxels in x, y, z order, as fssample writes them
    let c = m.chunk.as_mut().expect("voxels");
    let nv = (n as usize).pow(3);
    for i in 0..nv {
        let r = next();
        match ty {
            MRI_UCHAR => c[i] = (r & 0xff) as u8,
            MRI_SHORT => c[2 * i..2 * i + 2]
                .copy_from_slice(&(((r % 65536) as i64 - 32768) as i16).to_le_bytes()),
            MRI_INT => c[4 * i..4 * i + 4].copy_from_slice(
                &(((r % 4_294_967_296) as i64 - 2_147_483_648) as i32).to_le_bytes(),
            ),
            _ => c[4 * i..4 * i + 4]
                .copy_from_slice(&(((r >> 20) % 100_000) as f32 / 16.0).to_le_bytes()),
        }
    }
    let mut st2: u64 = 0x77;
    let mut next2 = move || {
        st2 = st2
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        st2 >> 11
    };
    let p: Vec<f64> = if grid {
        let (c, s) = (0.999_f64, 0.044_710_177_812_216_3_f64);
        let mut p = Vec::with_capacity(3 * nv);
        for z in 0..n {
            for y in 0..n {
                for x in 0..n {
                    let (x, y, z) = (f64::from(x), f64::from(y), f64::from(z));
                    p.extend([c * x - s * y + 1.3, s * x + c * y - 0.7, z + 0.25]);
                }
            }
        }
        p
    } else {
        (0..3 * ns)
            .map(|_| (next2() % 1_000_003) as f64 / 1_000_003.0 * f64::from(n + 2) - 1.0)
            .collect()
    };
    let fnv = |h: u64, v: f64| (h ^ v.to_bits()).wrapping_mul(0x100000001b3);
    let s = VolumeSampler::new(&m).expect("a volume sampler");
    for k in 0..rounds {
        let t0 = Instant::now();
        let mut h = 0xcbf29ce484222325u64;
        for q in p.as_chunks::<3>().0 {
            let mut v = 0.0;
            sample_volume_frame_general(&mut g, &mut err, &m, q[0], q[1], q[2], 0, &mut v);
            h = fnv(h, v);
        }
        let e = t0.elapsed().as_secs_f64();
        println!("general {name} {order} round {k} seconds {e:.4} hash {h:016x}");
        let t0 = Instant::now();
        let mut h = 0xcbf29ce484222325u64;
        for q in p.as_chunks::<3>().0 {
            let mut v = 0.0;
            s.sample(&mut g, &mut err, &m, q[0], q[1], q[2], 0, &mut v);
            h = fnv(h, v);
        }
        let e = t0.elapsed().as_secs_f64();
        println!("volume {name} {order} round {k} seconds {e:.4} hash {h:016x}");
    }
}
