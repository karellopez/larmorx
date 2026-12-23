// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `fs_place_unit [--n-threads N] [--fix] <mris_place_surface's arguments>` (relay 78 of track D):
//! the port's `mris_place_surface` with each positioning replaced by a digest of the surface it
//! would receive, the lines of `validation/probes/fs-place-surface/place_unit.cpp` (FreeSurfer's
//! program built from the tag with the same replacement) in the file `PLACE_OUT` names, the values
//! in `PLACE_RAW`'s.

use std::io::Write;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_cortex::mris_place_surface::main::run_probed;
use larmorx_freesurfer_surf::mris::Mris;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut threads = 1;
    let mut mode = UpstreamDefects::Reproduce;
    while let Some(a) = args.first().cloned() {
        match a.as_str() {
            "--n-threads" => {
                threads = args[1].parse().expect("a thread count");
                args.drain(..2);
            }
            "--fix" => {
                mode = UpstreamDefects::Fix;
                args.remove(0);
            }
            _ => break,
        }
    }
    let out = std::env::var("PLACE_OUT").expect("PLACE_OUT");
    let raw = std::env::var("PLACE_RAW").ok();
    let mut text = String::new();
    let mut iter = 0;
    let mut probe = |m: &Mris, _: i32| {
        let n = m.nvertices as usize;
        type Get = fn(&larmorx_freesurfer_surf::mris::Vertex) -> f32;
        let fields: [(&str, Get); 24] = [
            ("x", |v| v.x),
            ("y", |v| v.y),
            ("z", |v| v.z),
            ("nx", |v| v.nx),
            ("ny", |v| v.ny),
            ("nz", |v| v.nz),
            ("val", |v| v.val),
            ("val2", |v| v.val2),
            ("d", |v| v.d),
            ("mean", |v| v.mean),
            ("curv", |v| v.curv),
            ("targx", |v| v.targx),
            ("targy", |v| v.targy),
            ("targz", |v| v.targz),
            ("origx", |v| v.origx),
            ("origy", |v| v.origy),
            ("origz", |v| v.origz),
            ("whitex", |v| v.whitex),
            ("whitey", |v| v.whitey),
            ("whitez", |v| v.whitez),
            ("marked", |v| f32::from(v.marked)),
            ("marked2", |v| f32::from(v.marked2)),
            ("ripflag", |v| f32::from(v.ripflag)),
            ("annotation", |v| v.annotation as f32),
        ];
        let mut all = Vec::with_capacity(96 * n);
        for (name, get) in fields {
            let mut h = 0xcbf2_9ce4_8422_2325u64;
            for vno in 0..n {
                for b in get(m.vertex(vno)).to_bits().to_le_bytes() {
                    h ^= u64::from(b);
                    h = h.wrapping_mul(0x100_0000_01b3);
                    all.push(b);
                }
            }
            text.push_str(&format!("{iter} {name} {h:016x}\n"));
        }
        if let Some(r) = &raw {
            std::fs::write(format!("{r}.{iter}"), &all).expect("PLACE_RAW");
        }
        iter += 1;
    };
    let settings = Settings::of_process(threads, mode);
    let status = run_probed(
        &args,
        &settings,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
        Some(&mut probe),
        Default::default(),
    );
    let _ = std::io::stdout().flush();
    std::fs::write(out, text).expect("PLACE_OUT");
    std::process::exit(i32::from(status));
}
