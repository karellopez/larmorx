// SPDX-License-Identifier: Apache-2.0
//! The part of a program that `bbregister` runs: `mri_fwhm --so --fwhm <mm> --i <volume> --o <volume>` (`specs/mri_fwhm.md` §2, §3.1).
//! It is none of larmorx's commands: it knows the options the script gives it.

use larmorx_core::cscan::sscanf_f64;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::mri::types;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::volume::Dst;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_volumes::formats::AnyFormat;

use crate::speech::say;

/// The word after an option.
fn after<'a>(argv: &'a [Vec<u8>], option: &str) -> &'a [u8] {
    let at = argv.iter().position(|w| w == option.as_bytes());
    at.and_then(|k| argv.get(k + 1)).map_or(b"", |w| &w[..])
}

/// `mri_fwhm --so`: a volume smoothed by a Gaussian of a width.
pub(crate) fn smooth_only(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (from, to) = (after(argv, "--i"), after(argv, "--o"));
    let width = sscanf_f64(after(argv, "--fwhm")).unwrap_or(0.0);
    let Some(m) = p.read_volume(from, larmorx_fs_core::io::ftype::UNKNOWN, true)? else {
        return Ok(1);
    };
    let mut m = match m.kind {
        types::FLOAT => m,
        _ => p
            .mri_change_type(&m, types::FLOAT, 0.0, 0.999, 1)?
            .ok_or(Stop::Exit(1))?,
    };
    let g = &m.geom;
    let voxel = f64::from(g.xsize * g.ysize * g.zsize);
    let count = [g.width, g.height, g.depth]
        .iter()
        .map(|&n| f64::from(n))
        .product::<f64>();
    say(p, &[b"voxelvolume ", &sprintf_f64(b"%g", voxel), b" mm3"]);
    let region = sprintf_f64(b"%f", count * voxel);
    say(
        p,
        &[
            b"Search region is ",
            format!("{count:.0}").as_bytes(),
            b" voxels = ",
            &region,
            b" mm3",
        ],
    );
    if width > 0.0 {
        let gstd = width / larmorx_core::math::log(256.0).sqrt();
        let numbers = [sprintf_f64(b"%f", width), sprintf_f64(b"%f", gstd)];
        say(
            p,
            &[
                b"Smoothing input by fwhm=",
                &numbers[0],
                b", gstd=",
                &numbers[1],
            ],
        );
        let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
        p.mri_gaussian_smooth(&mut m, gstd, 1, Dst::Src, threads)?;
    } else {
        if m.nframes > 1 {
            p.put_err(b"larmorx does not measure the smoothness of a volume of several frames yet, which a width of 0 asks of mri_fwhm\n");
            return Ok(1);
        }
        say(p, &[b"Polynomial detrending, order = 0\nDetrending"]);
    }
    say(p, &[b"Saving to ", to]);
    if p.write_named(&mut m, to)? != 0 {
        return Ok(1);
    }
    if width > 0.0 {
        say(p, &[b"SmoothOnly requested, so exiting now"]);
        return Ok(0);
    }
    // (one frame has no correlation over time)
    say(p, &[b"Computing spatial AR1 in volume.\nfMRIspatialAR1(): hit 0 voxels\nWARNING: no voxels in AR1 computation"]);
    say(p, &[b"ar1mn = (-nan,-nan,-nan)\ncolfwhm   = -nan\nrowfwhm   = -nan\nslicefwhm = -nan\noutfwhm = -nan"]);
    say(
        p,
        &[b"reselvolume -nan\nnresels -nan\nnvoxperresel -nan\nmri_fwhm done"],
    );
    Ok(0)
}
