// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The port's side of `validation/probes/fs-farid` (track A's relay 76): the source's
//! voxel-to-voxel transform to the target refined by [`mri_farid_align_images`], the program's own
//! lines on standard output, then `m <row> <col> <bits>` for each element of the result, as
//! FreeSurfer's `fsfarid` prints them.
//!
//!     cargo run --release --example fs_farid_probe -p larmorx-freesurfer-gca -- <source> <target> [fix|reproduce]

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_gca::farid::mri_farid_align_images;
use larmorx_freesurfer_volume::orient::mri_get_voxel_to_voxel_xform;

fn status(e: Fatal) -> i32 {
    match e {
        Fatal::Exit(code) => code & 0xff,
        _ => 134,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: fs_farid_probe <source> <target> [fix|reproduce]");
        std::process::exit(1);
    }
    let mode = if args.get(3).map(String::as_str) == Some("reproduce") {
        UpstreamDefects::Reproduce
    } else {
        UpstreamDefects::Fix
    };
    larmorx_freesurfer_gca::register_io();
    let mut g = Globals::new(mode);
    g.comm = "fsfarid".into();
    let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
    let env = Environment::default();
    let mut read = |g: &mut Globals, name: &str| match larmorx_freesurfer_io::mriio::mri_read(
        g, &mut out, &mut err, &env, None, name, -1, true, -1, -1,
    ) {
        Ok(Some(m)) => m,
        Ok(None) => {
            eprintln!("fsfarid: cannot read the volumes");
            std::process::exit(1);
        }
        Err(e) => std::process::exit(status(e)),
    };
    let src = read(&mut g, &args[1]);
    let tgt = read(&mut g, &args[2]);
    let run = |g: &mut Globals| -> Result<_, Fatal> {
        let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
        let m = mri_get_voxel_to_voxel_xform(g, &mut out, &mut err, &src, &tgt)?;
        mri_farid_align_images(g, &mut out, &mut err, &src, &tgt, m)
    };
    let m = match run(&mut g) {
        Ok(m) => m,
        Err(e) => std::process::exit(status(e)),
    };
    for r in 1..=4 {
        for c in 1..=4 {
            println!("m {r} {c} {:08x}", m.relt(r, c).to_bits());
        }
    }
    g.notices.print(&mut std::io::stderr());
}
