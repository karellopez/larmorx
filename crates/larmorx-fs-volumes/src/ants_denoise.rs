// SPDX-License-Identifier: Apache-2.0
//! `AntsDenoiseImageFs` (`specs/AntsDenoiseImageFs.md`): every frame of a volume denoised by an
//! adaptive non-local means filter. The filter is larmorx's own
//! ([`larmorx_image::adaptive_denoising`]); this module is FreeSurfer's program around it.

use larmorx_core::defects::{FS_1333, FS_1334};
use larmorx_fs_core::messages::exit_status;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::{Process, Stop};
use larmorx_image::VolumeRef;
use larmorx_image::adaptive_denoising::{AdaptiveNlmParameters, adaptive_non_local_means};

use crate::argparse::{Flag, Kind, Parsed, Takes, parse};
use crate::input::Reader;
use crate::itk_image::grid;
use crate::voxels::{PIECE, frame, store};

const HELP: &[u8] = include_bytes!("ants_denoise.help.txt");
const FLAGS: [Flag; 3] = [
    Flag::new(Some(b"-i"), b"--input", Takes::One(Kind::Text)).required(),
    Flag::new(Some(b"-o"), b"--output", Takes::One(Kind::Text)).required(),
    Flag::new(None, b"--rician", Takes::No),
];
// (their places in the list)
const INPUT: usize = 0;
const OUTPUT: usize = 1;
const RICIAN: usize = 2;

/// The command line and what the program does (§2).
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let Parsed::Run(given) = parse(p, argv, &FLAGS, HELP)? else {
        return Ok(0);
    };
    let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
    p.set_io_threads(threads);
    let input = given.text(INPUT).unwrap_or_default();
    let Some(mut m) = Reader::default().read_named(p, input)? else {
        if p.mode().fix() {
            p.note(&FS_1333, "an error: the input could not be read");
            return Ok(1);
        }
        p.note(&FS_1333, "FreeSurfer's crash");
        return Ok(139);
    };

    let mut parameters = AdaptiveNlmParameters::denoise_image(3, given.has(RICIAN));
    parameters.upstream_defects = p.mode();
    parameters.glibc_math = p.mode().reproduce();
    for f in 0..m.nframes {
        let grid = grid(&m.geom).map_err(|e| e.end(p))?;
        let voxels = frame(p, &m, f, threads)?;
        let image = VolumeRef::new(&voxels, &grid.size, &grid.spacing);
        let denoised = match adaptive_non_local_means(image, None, &parameters, threads) {
            Ok(d) => d,
            Err(e) => {
                p.fatal(1, format!("denoising: {e}").as_bytes())?;
                return Ok(1);
            }
        };
        drop(voxels);
        for n in &denoised.notices {
            p.note(n.defect, n.detail.clone());
        }
        let denoised = denoised.denoised;
        store(
            p,
            &mut m,
            f,
            (threads, PIECE),
            || (),
            |(), k, to| {
                to.copy_from_slice(&denoised[k..k + to.len()]);
            },
        )?;
    }

    let output = given.text(OUTPUT).unwrap_or_default();
    let status = p.mri_write(&mut m, output, -1)?;
    if status != 0 {
        if p.mode().fix() {
            p.note(&FS_1334, "the writer's exit status");
            return Ok(exit_status(status));
        }
        p.note(&FS_1334, "exit status 0");
    }
    Ok(0)
}
