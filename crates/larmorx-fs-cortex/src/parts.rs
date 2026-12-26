// SPDX-License-Identifier: Apache-2.0
//! The parts of two programs that `bbregister` runs: `mri_fwhm --so --fwhm <mm> --i <volume> --o <volume>` (`specs/mri_fwhm.md`
//! §2, §3.1) and `mri_surf2surf --reg <a> --reg-diff <b> --sval-xyz <surface> --rms <file> --s <subject> --hemi <h>`
//! (`specs/mri_surf2surf.md` §1 to §3, §9). Neither is one of larmorx's commands: they know the options the script gives them.

use larmorx_core::cscan::sscanf_f64;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::clib::strerror;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::errno_of;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::types;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::volume::Dst;
use larmorx_fs_core::volume::ltaread::RegisterRead;
use larmorx_fs_core::{Process, Stop, system};
use larmorx_fs_surf::read;
use larmorx_fs_volumes::formats::AnyFormat;

/// The word after an option.
fn after<'a>(argv: &'a [Vec<u8>], option: &str) -> &'a [u8] {
    let at = argv.iter().position(|w| w == option.as_bytes());
    at.and_then(|k| argv.get(k + 1)).map_or(b"", |w| &w[..])
}

fn say(p: &mut Process, parts: &[&[u8]]) {
    let mut line = parts.concat();
    line.push(b'\n');
    p.put_out(&line);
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

/// `mri_surf2surf --rms`: how far two registrations take a surface's vertices apart.
pub(crate) fn distances(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let subjects = p.env.get("SUBJECTS_DIR").unwrap_or_default().to_vec();
    let (subject, side) = (after(argv, "--s"), after(argv, "--hemi"));
    settings(p, argv, &subjects, subject, side);
    let mut registrations = Vec::new();
    for option in ["--reg", "--reg-diff"] {
        let mut got = RegisterRead::default();
        if p.read_register(after(argv, option), &mut got)? != 0 {
            return Ok(1);
        }
        registrations.push(got.matrix.ok_or(Stop::Exit(1))?);
    }
    let surface =
        |name: &[u8]| [&subjects[..], b"/", subject, b"/surf/", side, b".", name].concat();
    let sphere = surface(b"sphere.reg");
    say(p, &[b"Reading source surface reg ", &sphere]);
    if read::mris_read(p, &sphere, true)?.is_none() {
        let text = [b"mri_surf2surf: could not read surface ", &sphere[..]].concat();
        p.error_exit(-1, &text)?;
    }
    say(p, &[b"Loading source data"]);
    let white = surface(after(argv, "--sval-xyz"));
    say(p, &[b"Reading surface file ", &white]);
    let Some(white) = read::mris_read(p, &white, true)? else {
        return Ok(1);
    };
    say(p, &[b"Computing diff in registration matrices"]);
    let mut d = registrations[0].clone();
    for (i, j) in (1..=4).flat_map(|i| (1..=4).map(move |j| (i, j))) {
        d.set(i, j, registrations[0].at(i, j) - registrations[1].at(i, j));
    }
    say(p, &[b"Applying linear registration transform"]);
    p.matrix_print(Some(false), Some(&d), 5);
    say(p, &[b"Computing RMS"]);
    let numbers = lengths(&d, (0..white.position.len()).map(|v| white.position.at(v)));
    let [mean, least, most, count] = numbers;
    let mut text = Vec::new();
    for v in [mean, least, most] {
        text.extend_from_slice(&sprintf_f64(b"%13.10lf ", v));
    }
    text.extend_from_slice(format!("{count:.0}").as_bytes());
    say(p, &[b"RMS ", &text]);
    let to = after(argv, "--rms");
    text.push(b'\n');
    if let Err(e) = std::fs::write(path_of(to), &text) {
        p.put_err(&[to, b": ", strerror(errno_of(&e)).as_bytes(), b"\n"].concat());
        return Ok(1);
    }
    Ok(0)
}

/// The mean, the smallest, the largest and the count of the points' lengths once a matrix moved them.
fn lengths(d: &Matrix, points: impl Iterator<Item = [f32; 3]>) -> [f64; 4] {
    let (mut sum, mut least, mut most, mut n) = (0.0f64, f64::INFINITY, 0.0f64, 0.0f64);
    for [x, y, z] in points {
        let row = |i: i32| d.at(i, 1) * x + d.at(i, 2) * y + d.at(i, 3) * z + d.at(i, 4);
        let [a, b, c] = [row(1), row(2), row(3)];
        let far = f64::from((a * a + b * b + c * c).sqrt());
        sum += far;
        least = least.min(far);
        most = most.max(far);
        n += 1.0;
    }
    [sum / n, least, most, n]
}

/// What `mri_surf2surf` prints of its settings.
fn settings(p: &mut Process, argv: &[Vec<u8>], subjects: &[u8], subject: &[u8], side: &[u8]) {
    let folder = system::working_directory().unwrap_or_default();
    say(p, &[b"\n8.2.0\n"]);
    say(p, &[b"setenv SUBJECTS_DIR ", subjects]);
    say(p, &[b"cd ", &folder]);
    say(p, &[&argv.join(&b' '), b" \n"]);
    let (name, host, user) = (
        system::system_name(),
        system::host_name().unwrap_or_default(),
        p.user_name(),
    );
    say(p, &[b"sysname  ", &name]);
    say(p, &[b"hostname ", &host]);
    say(p, &[b"machine  ", &system::machine_type()]);
    say(p, &[b"user     ", &user]);
    for (what, value) in [
        ("srcsubject", subject),
        ("srcval    ", b"(null)"),
        ("srctype   ", b""),
        ("trgsubject", subject),
        ("trgval    ", b"(null)"),
        ("trgtype   ", b""),
        ("srcsurfreg", b"sphere.reg"),
        ("trgsurfreg", b"sphere.reg"),
        ("srchemi   ", side),
        ("trghemi   ", side),
        ("frame     ", b"0"),
        ("fwhm-in   ", b"0"),
        ("fwhm-out  ", b"0"),
        ("label-src ", b"(null)"),
        ("label-trg ", b"(null)"),
        ("OKToRevFaceOrder ", b"1"),
        ("UseDualHemi", b"0"),
    ] {
        say(p, &[what.as_bytes(), b" = ", value]);
    }
}
