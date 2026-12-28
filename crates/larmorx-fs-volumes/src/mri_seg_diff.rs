// SPDX-License-Identifier: Apache-2.0
//! `mri_seg_diff` (`specs/freesurfer-small-scripts.md` §15): what was changed from one segmentation to another, and such
//! changes put into a segmentation.

use larmorx_core::defects::{FS_1807, FS_1808};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::version::VERSION;
use larmorx_fs_core::{Process, Stop, system};

use crate::ends::failed;
use crate::formats::AnyFormat;
use crate::small::Volumes;
use crate::voxels::{PIECE, Reading, in_pieces, like};

const USAGE: &[u8] = include_bytes!("mri_seg_diff.usage.txt");
const HELP: &[u8] = include_bytes!("mri_seg_diff.help.txt");
/// The value of a voxel that was not changed.
const UNCHANGED: i32 = 256;

/// The command line's settings.
#[derive(Default)]
struct Options {
    seg1: Option<Vec<u8>>,
    seg2: Option<Vec<u8>>,
    diff: Option<Vec<u8>>,
    diff_in: Option<Vec<u8>>,
    merged: Option<Vec<u8>>,
    force: bool,
    only_options: bool,
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, argv) = p.handle_version_option(argv, b"mri_seg_diff");
    p.diag_init();
    let args = argv.get(1..).unwrap_or_default();
    if args.is_empty() && versions > 0 {
        return Ok(0);
    }
    if args.is_empty() {
        p.put_out(USAGE);
        return Ok(1);
    }
    let o = options(p, args)?;
    if let Some(what) = lacking(&o) {
        p.put_out(format!("ERROR: {what}\n").as_bytes());
        return Ok(1);
    }
    if o.only_options {
        return Ok(0);
    }
    report(p, &o, &argv);
    if !p.env.is_set("SUBJECTS_DIR") {
        p.put_out(b"ERROR: SUBJECTS_DIR not defined in environment\n");
        return Ok(1);
    }
    let mut reader = Volumes::default();
    let mut read = |p: &mut Process, name: &Option<Vec<u8>>| {
        let name = name.as_deref().unwrap_or_default();
        reader.need(p, name)
    };
    let first = read(p, &o.seg1)?;
    if let Some(name) = &o.diff {
        p.put_out(b"Computing difference between segmentations\n");
        let second = read(p, &o.seg2)?;
        let (mut out, changed) = joined(p, [&second, &first, &second], |was, is| {
            if was == is { UNCHANGED } else { is }
        })?;
        drop((first, second));
        if changed {
            p.put_out(b"A difference found, saving.\n");
        } else {
            p.put_out(b"No difference found.\n");
            if !o.force {
                return Ok(0);
            }
            p.put_out(b" ... but saving diff file anyway.\n");
        }
        return write(p, &mut out, name);
    }
    p.put_out(b"Merging difference segmentation\n");
    let changes = read(p, &o.diff_in)?;
    let (mut out, _) = joined(p, [&first, &first, &changes], |seg, change| {
        if change == UNCHANGED { seg } else { change }
    })?;
    drop((first, changes));
    write(p, &mut out, o.merged.as_deref().unwrap_or_default())
}

fn options(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options::default();
    let (mut rest, mut watch) = (args, false);
    while let Some((word, after)) = rest.split_first() {
        if watch {
            p.put_out(&[format!("{} ", rest.len()).as_bytes(), word, b"\n"].concat());
        }
        rest = after;
        let to = match &word.to_ascii_lowercase()[..] {
            b"--help" => {
                p.put_out(USAGE);
                p.put_out(HELP);
                return Err(Stop::Exit(1));
            }
            b"--version" => {
                p.put_out(format!("{VERSION}\n").as_bytes());
                return Err(Stop::Exit(1));
            }
            b"--debug" => {
                watch = true;
                continue;
            }
            b"--checkopts" => {
                o.only_options = true;
                continue;
            }
            b"--nocheckopts" => {
                o.only_options = false;
                continue;
            }
            b"--diff-force" => {
                o.force = true;
                continue;
            }
            b"--seg" | b"--seg1" => &mut o.seg1,
            b"--seg2" => &mut o.seg2,
            b"--diff" => &mut o.diff,
            b"--diff-in" => &mut o.diff_in,
            b"--merged" => &mut o.merged,
            _ => {
                p.put_err(&[b"ERROR: Option ", &word[..], b" unknown\n"].concat());
                if larmorx_fs_core::cmdargs::is_single_dash(word) {
                    p.put_err(&[b"       Did you really mean -", &word[..], b" ?\n"].concat());
                }
                return Err(Stop::Exit(255));
            }
        };
        let Some((value, after)) = rest.split_first() else {
            return Err(p.cmd_arg_n_err(word, 1));
        };
        *to = Some(value.clone());
        rest = after;
    }
    Ok(o)
}

/// What a command line lacks, or has too much of.
fn lacking(o: &Options) -> Option<&'static str> {
    if o.seg1.is_none() {
        return Some("need an input segmentation");
    }
    match (&o.diff, &o.diff_in) {
        (None, None) => Some("no diff file specified"),
        (Some(_), Some(_)) => Some("cannot specify --diff and --diff-in"),
        (Some(_), None) if o.seg2.is_none() => Some("--seg2 with --diff"),
        (Some(_), None) => o
            .merged
            .as_ref()
            .map(|_| "cannot spec --merged with --diff"),
        (None, Some(_)) if o.merged.is_none() => Some("must spec --merged with --diff-in"),
        (None, Some(_)) => o.seg2.as_ref().map(|_| "cannot spec --seg2 with --diff-in"),
    }
}

/// What is about to be done, where and by whom.
fn report(p: &mut Process, o: &Options, argv: &[Vec<u8>]) {
    let given = |v: &Option<Vec<u8>>| v.clone().unwrap_or_else(|| b"(null)".to_vec());
    let call: Vec<u8> = argv.iter().flat_map(|w| [&w[..], b" "].concat()).collect();
    let rows = [
        ("cwd", system::working_directory().unwrap_or_default()),
        ("cmdline", call),
        ("sysname ", system::system_name()),
        ("hostname", system::host_name().unwrap_or_default()),
        ("machine ", system::machine_type()),
        ("user    ", p.user_name()),
        ("Seg1    ", given(&o.seg1)),
        ("Seg2    ", given(&o.seg2)),
        ("Diff    ", given(&o.diff)),
        ("InDiff  ", given(&o.diff_in)),
        ("Merged  ", given(&o.merged)),
        ("ForceDiff", i32::from(o.force).to_string().into_bytes()),
    ];
    let mut out = format!("\n{VERSION}\n").into_bytes();
    for (name, value) in rows {
        out.extend_from_slice(&[name.as_bytes(), b" ", &value, b"\n"].concat());
    }
    p.put_out(&out);
}

/// The whole number in a voxel: its value cut towards 0, as the processor cuts it.
pub(crate) fn whole(v: f32) -> i32 {
    if v.abs() < 2_147_483_648.0 {
        v as i32
    } else {
        i32::MIN
    }
}

/// A volume of whole numbers on `grid`'s grid, each made from the two volumes' first frames; whether any is not
/// [`UNCHANGED`].
fn joined(
    p: &mut Process,
    [grid, a, b]: [&Mri; 3],
    of: impl Fn(i32, i32) -> i32 + Sync,
) -> Result<(Mri, bool), Stop> {
    let size = |m: &Mri| [m.geom.width, m.geom.height, m.geom.depth];
    let (x, y) = (size(a), size(b));
    let mut held = Vec::new();
    let sides = if x == y {
        [Reading::of(p, a, 0)?, Reading::of(p, b, 0)?]
    } else {
        if p.mode().fix() {
            p.note(&FS_1807, "an error");
            let [x, y] = [x, y].map(|n| n.map(|n| n.to_string()).join(" x "));
            return Err(failed(
                p,
                &[format!("ERROR: the two volumes have different sizes: {x} and {y}").as_bytes()],
            ));
        }
        p.note(&FS_1807, "the voxels one volume does not have read as 0");
        for m in [a, b] {
            held.push(Reading::of_floats(on(m, size(grid))));
        }
        let second = held.pop().unwrap_or_else(|| Reading::of_floats(Vec::new()));
        [
            held.pop().unwrap_or_else(|| Reading::of_floats(Vec::new())),
            second,
        ]
    };
    let mut out = like(p, grid, types::INT, 1)?;
    let threads = p.io_threads();
    let mut changed = false;
    if let Some(bytes) = out.voxels.as_deref_mut() {
        let words = bytes.as_chunks_mut::<4>().0;
        in_pieces(threads, words, |k, to| {
            let mut values = [[0f32; PIECE]; 2];
            for (side, values) in sides.iter().zip(&mut values) {
                side.read(k, &mut values[..to.len()]);
            }
            for (i, to) in to.iter_mut().enumerate() {
                *to = of(whole(values[0][i]), whole(values[1][i])).to_le_bytes();
            }
        });
        changed = words.iter().any(|w| i32::from_le_bytes(*w) != UNCHANGED);
    }
    Ok((out, changed))
}

/// A volume's first frame on a grid of another size, 0 where it has no voxel.
fn on(m: &Mri, [w, h, d]: [i32; 3]) -> Vec<f32> {
    let mut out = Vec::new();
    for z in 0..d {
        for y in 0..h {
            out.extend((0..w).map(|x| m.inside_vox_val(x, y, z, 0).unwrap_or_default()));
        }
    }
    out
}

/// The output; FS-1808: FreeSurfer ends as if it had been written.
fn write(p: &mut Process, m: &mut Mri, name: &[u8]) -> Result<i32, Stop> {
    if p.write_named(m, name)? == 0 {
        return Ok(0);
    }
    let fix = p.mode().fix();
    p.note(&FS_1808, if fix { "status 1" } else { "status 0" });
    Ok(i32::from(fix))
}
