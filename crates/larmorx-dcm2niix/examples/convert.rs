// SPDX-License-Identifier: Apache-2.0
//! Converts a folder of DICOM files with dcm2niix's own arguments, for comparisons with the program
//! (`validation/investigations/dcm2niix/compare_series.py`); the command itself is a later part.
//!
//! `convert [--reproduce y] [--freesurfer y] [--threads N] [dcm2niix's options] -o OUTPUT FOLDER`

use std::io::{self, Write};
use std::path::PathBuf;

use larmorx_core::defects::UpstreamDefects;
use larmorx_dcm2niix::Stream;
use larmorx_dcm2niix::series::{
    Conflict, Folder, Options, Range16, Search, Sidecar, Stack, Which, convert,
};

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut o = Options::default();
    let mut out = Folder::default();
    let (mut numbers, mut level) = (Vec::new(), None);
    let mut input = PathBuf::new();
    let mut at = args.iter();
    while let Some(option) = at.next() {
        if !option.starts_with('-') {
            input = option.into();
            continue;
        }
        if option == "--terse" {
            o.name_endings = false;
            continue;
        }
        if let Ok(n @ -99..=-1) = option.parse::<i32>() {
            level = Some(n.unsigned_abs()).filter(|n| *n < 11);
            continue;
        }
        let value = at.next().map_or("", String::as_str);
        let first = value.chars().next().unwrap_or(' ').to_ascii_lowercase();
        let yes = !matches!(first, 'n' | '0');
        match option.as_str() {
            "--reproduce" if yes => o.prefs.defects = UpstreamDefects::Reproduce,
            "--freesurfer" => o.prefs.freesurfer = yes,
            "--threads" => o.n_threads = value.parse().unwrap_or(1),
            "--diffCyclingModeGE" => o.diffusion_cycling = value.parse().unwrap_or(-1),
            "-a" => o.by_folder = yes,
            "-b" => {
                o.sidecar = match first {
                    'n' | '0' => Sidecar::None,
                    'i' => Sidecar::Nothing,
                    'o' => Sidecar::Only,
                    _ => Sidecar::Beside,
                }
            }
            "-ba" => o.anonymous = yes,
            "-bi" => o.bids_subject = value.into(),
            "-bv" => o.bids_session = value.into(),
            "-c" => o.comment = if value.is_empty() { "\t" } else { value }.into(),
            "-d" => o.depth = value.parse().unwrap_or(5),
            "-f" => o.name = value.into(),
            "-i" => o.ignore_derived = yes,
            "-j" => o.compare_ge_times = yes,
            "-l" => {
                o.range16 = match first {
                    'o' => Range16::Kept,
                    'n' | '0' => Range16::Signed,
                    _ => Range16::Stretched,
                }
            }
            "-m" => match first {
                'n' | '0' => o.stack = Stack::Never,
                'y' | '1' => o.stack = Stack::Always,
                '2' => (o.stack, o.by_series_number) = (Stack::XRay, true),
                'o' => o.stack_varying = false,
                _ => {}
            },
            "-n" => match value.parse::<f64>() {
                Ok(n) if n < 0.0 => o.which = Which::List,
                Ok(n) => numbers.push(n),
                Err(_) => {}
            },
            "-o" => out.folder = value.into(),
            "-p" => o.philips_precise = yes,
            "-q" => {
                o.search = match first {
                    'y' => Search::Count,
                    'l' => Search::List,
                    _ => Search::No,
                }
            }
            "-s" => o.single_file = yes,
            "-t" => o.text = yes,
            "-v" => {
                o.prefs.verbose = match first {
                    'n' | '0' => 0,
                    'h' | '2' => 2,
                    _ => 1,
                }
            }
            "-w" => {
                o.conflict = match first {
                    '0' => Conflict::Skip,
                    '1' => Conflict::Overwrite,
                    _ => Conflict::AddLetter,
                }
            }
            "-x" => match first {
                'n' | '0' => o.crop = false,
                'i' => (o.crop, o.turn_3d) = (false, false),
                _ => o.crop = true,
            },
            "-y" => o.turn_rows = yes,
            "-z" => {
                o.volumes_apart = first == '3';
                out.gzip = matches!(first, 'i' | 'y' | 'o').then_some(6);
            }
            _ => {}
        }
    }
    if !numbers.is_empty() && o.which == Which::All {
        o.which = Which::These(numbers);
    }
    out.gzip = out.gzip.and(level.or(Some(6)));
    let done = convert(&input, &o, &mut out);
    let (mut stdout, mut stderr) = (io::stdout().lock(), io::stderr().lock());
    for (stream, bytes) in done.messages.iter() {
        match stream {
            Stream::Out => stdout.write_all(bytes)?,
            Stream::Err => stderr.write_all(bytes)?,
        }
    }
    for notice in &done.notices {
        writeln!(stderr, "larmorx: {}", notice.line())?;
    }
    stdout.flush()?;
    std::process::exit(done.status)
}
