// SPDX-License-Identifier: Apache-2.0
//! A long series read as a stream: only the voxels that the cortex touches are kept.
//!
//! A functional series is mostly voxels that no vertex' point falls in, and its file holds a volume after the other. Where the points
//! fall is known from its header, the registration and the surface alone. So they are found first, in silence, and then the file goes by
//! once, a few megabytes at a time, and leaves the touched voxels' values in the table of [`super::sample`]: a tenth of the memory the
//! whole series takes. What the program says, and the order in which it says it, stay as they are, because the steps are then run again
//! with the volume's header in the volume's place. Whatever is not plain (a file cut short, values with a scale, a map of shifts) is read
//! whole.
//!
//! On several threads the library unpacks the file's pieces side by side and hands each one on as soon as it is there, whatever its place
//! in the file; a few voxels' rows of the table have a lock of their own.

use std::sync::{Mutex, PoisonError};

use larmorx_fs_core::io::gz::GzFile;
use larmorx_fs_core::mri::{Mri, types};

use super::sample::{Table, Wanted};

/// The size from which a series is worth it, in bytes.
pub(super) const LONG: u64 = 64 << 20;
/// What is read at a time.
const PIECE: usize = 2 << 20;
/// The volumes whose values are put into the table together.
const TOGETHER: usize = 16;
/// The bytes of a NIfTI-1 header.
const HEADER: usize = 348;

/// A number of the header.
fn at<const N: usize>(b: &[u8], place: usize) -> [u8; N] {
    std::array::from_fn(|k| b[place + k])
}

/// Where a NIfTI-1 file's values begin and what they are: whole or single-precision numbers of this machine's order, without a scale, as
/// many as the volume has; none for any other file.
fn plain(b: &[u8; HEADER], head: &Mri) -> Option<(usize, i32)> {
    let short = |k: usize| i16::from_le_bytes(at(b, k));
    let float = |k: usize| f32::from_le_bytes(at(b, k));
    if i32::from_le_bytes(at(b, 0)) != HEADER as i32 || b[344..347] != *b"n+1" {
        return None;
    }
    let kind = match short(70) {
        2 => types::UCHAR,
        4 => types::SHORT,
        8 => types::INT,
        16 => types::FLOAT,
        _ => return None,
    };
    let (slope, inter) = (float(112), float(116));
    if !(slope == 0.0 || slope == 1.0 && inter == 0.0) {
        return None;
    }
    let g = &head.geom;
    let dims = [g.width, g.height, g.depth, head.nframes];
    let own: [i32; 4] = std::array::from_fn(|k| i32::from(short(42 + 2 * k)));
    let more = short(40) > 4 && (5..=short(40).min(7) as usize).any(|k| short(40 + 2 * k) > 1);
    let begin = float(108);
    let whole = begin >= HEADER as f32 && begin.fract() == 0.0 && begin < 1e6;
    (own == dims && !more && whole).then_some((begin as usize, kind))
}

/// The bytes of a value.
fn size(kind: i32) -> usize {
    match kind {
        types::UCHAR => 1,
        types::SHORT => 2,
        _ => 4,
    }
}

/// The touched voxels' values out of a piece of a volume: `from` begins at the voxel `first`; `voxels` are those inside it.
fn picked(kind: i32, from: &[u8], first: usize, voxels: &[usize], to: &mut [f32]) {
    macro_rules! pick {
        ($t:ty) => {{
            let from = from.as_chunks::<{ size_of::<$t>() }>().0;
            for (to, &v) in to.iter_mut().zip(voxels) {
                *to = <$t>::from_le_bytes(from[v - first]) as f32;
            }
        }};
    }
    match kind {
        types::UCHAR => pick!(u8),
        types::SHORT => pick!(i16),
        types::INT => pick!(i32),
        _ => pick!(f32),
    }
}

/// Reads exactly these bytes; false at the end of the file or an error.
fn filled(file: &mut GzFile, to: &mut [u8]) -> bool {
    let mut done = 0;
    while done < to.len() {
        match file.gzread_copied(&mut to[done..]) {
            (n, copied) if n > 0 => done += copied,
            _ => return false,
        }
    }
    true
}

/// The touched voxels' values of a series whose pieces come in any order from several threads; false: nothing was read, and the table holds
/// whatever came.
fn seen(
    file: &mut GzFile,
    kind: i32,
    all: usize,
    voxels: &[usize],
    table: &mut Table,
    threads: usize,
) -> bool {
    let (bytes, frames) = (size(kind), table.frames);
    let blocks: Vec<Mutex<&mut [f32]>> = table.rows(TOGETHER * 16).map(Mutex::new).collect();
    let show = |at: u64, piece: &[u8]| {
        // (a piece may hold the end of a volume and the beginning of the next ones)
        let mut first = at as usize / bytes;
        let end = first + piece.len() / bytes;
        let mut rest = piece;
        while first < end {
            let (frame, voxel) = (first / all, first % all);
            let n = (all - voxel).min(end - first);
            let (own, after) = rest.split_at(n * bytes);
            let from = voxels.partition_point(|&k| k < voxel);
            let to = voxels.partition_point(|&k| k < voxel + n);
            let mut values = vec![0f32; to - from];
            picked(kind, own, voxel, &voxels[from..to], &mut values);
            let mut k = from;
            while k < to {
                let (block, last) = (
                    k / (TOGETHER * 16),
                    to.min((k / (TOGETHER * 16) + 1) * TOGETHER * 16),
                );
                let mut rows = blocks[block].lock().unwrap_or_else(PoisonError::into_inner);
                for v in k..last {
                    rows[v % (TOGETHER * 16) * frames + frame] = values[v - from];
                }
                k = last;
            }
            (first, rest) = (first + n, after);
        }
    };
    file.visit((all * frames * bytes) as u64, bytes, &show, threads)
}

/// The table of a series' touched voxels, read from its file; none where the file is not plain or not whole.
pub(super) fn table(name: &[u8], head: &Mri, wanted: &Wanted, threads: usize) -> Option<Table> {
    let mut file = GzFile::open(name, b"rb").ok()?;
    let mut header = [0; HEADER];
    if !filled(&mut file, &mut header) {
        return None;
    }
    let (begin, kind) = plain(&header, head)?;
    if !filled(&mut file, &mut vec![0; begin - HEADER]) {
        return None;
    }
    let extent = [0, 1, 2].map(|k| head.geom.extent(k).max(0) as usize);
    let (mut table, voxels) = Table::bare(extent, head.nframes as usize, wanted);
    let bytes = size(kind);
    let all = extent.iter().product::<usize>();
    if threads > 1 && seen(&mut file, kind, all, &voxels, &mut table, threads) {
        let _ = file.close();
        return Some(table);
    }
    let some = PIECE / bytes;
    // the pieces of one volume: where each begins, how many values it holds, and which of the touched voxels
    let parts: Vec<_> = (0..all)
        .step_by(some)
        .map(|first| {
            let n = some.min(all - first);
            let inside = |v: usize| voxels.partition_point(|&k| k < v);
            (first, n, inside(first)..inside(first + n))
        })
        .collect();
    let mut piece = vec![0; some.min(all) * bytes];
    let mut together = vec![0f32; voxels.len() * TOGETHER];
    for frame in 0..table.frames {
        let waiting = frame % TOGETHER;
        let to = &mut together[waiting * voxels.len()..][..voxels.len()];
        for (first, n, inside) in &parts {
            let piece = &mut piece[..n * bytes];
            if !filled(&mut file, piece) {
                return None;
            }
            let voxels = &voxels[inside.clone()];
            picked(kind, piece, *first, voxels, &mut to[inside.clone()]);
        }
        if waiting + 1 == TOGETHER || frame + 1 == table.frames {
            table.put(frame - waiting, &together[..(waiting + 1) * voxels.len()]);
        }
    }
    // (what comes after the values is nobody's to judge: the library does not read it either)
    let _ = file.close();
    Some(table)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use larmorx_core::defects::UpstreamDefects;
    use larmorx_fs_core::{Environment, Process};

    use super::super::sample::{Gather, Place, Rounding, Voxels, place};
    use super::*;

    const EXTENT: [usize; 3] = [7, 6, 5];
    const FRAMES: usize = 35;

    /// A series' bytes: a header with an extension after it, and the values.
    fn file(code: i16, slope: f32, frames: i16, values: &[u8]) -> Vec<u8> {
        let mut b = vec![0u8; 368];
        b[..4].copy_from_slice(&348i32.to_le_bytes());
        for (k, v) in [4, 7, 6, 5, frames, 1, 1, 1].into_iter().enumerate() {
            b[40 + 2 * k..][..2].copy_from_slice(&i16::to_le_bytes(v));
        }
        b[70..72].copy_from_slice(&code.to_le_bytes());
        b[108..112].copy_from_slice(&368f32.to_le_bytes());
        b[112..116].copy_from_slice(&slope.to_le_bytes());
        b[344..348].copy_from_slice(b"n+1\0");
        b.extend_from_slice(values);
        b
    }

    #[test]
    fn as_the_whole_volume() {
        let sink = || Box::new(std::io::sink());
        let env = Environment::from_pairs([("HOME", "/none")]);
        let mut p = Process::new(env, UpstreamDefects::Fix, sink(), sink());
        let head = p.mri_alloc_header(7, 6, 5, types::FLOAT, FRAMES as i32);
        let head = head.expect("a header");
        let points = [
            [0.2, 1.7, 3.0],
            [6.4, 5.4, 4.4],
            [2.0, 2.0, 2.0],
            [-3.0, 0.0, 0.0],
        ];
        let places: Vec<Place> = points.map(|x| place(EXTENT, Rounding::Round, x)).to_vec();
        let count = EXTENT.iter().product::<usize>() * FRAMES;
        let dir = tempfile::tempdir().expect("a folder");
        for (code, kind) in [
            (2, types::UCHAR),
            (4, types::SHORT),
            (8, types::INT),
            (16, types::FLOAT),
        ] {
            let values: Vec<u8> = (0..count as i32)
                .flat_map(|k| match kind {
                    types::UCHAR => (k % 251).to_le_bytes()[..1].to_vec(),
                    types::SHORT => ((k * 7 % 30011 - 15000) as i16).to_le_bytes().to_vec(),
                    types::INT => (k * 65_537).to_le_bytes().to_vec(),
                    _ => (k as f32 / 8.0 - 99.0).to_le_bytes().to_vec(),
                })
                .collect();
            for trilinear in [true, false] {
                let wanted = Wanted {
                    places: &places,
                    vertices: 4,
                    steps: 1,
                    trilinear,
                    gather: Gather::Mean,
                };
                let ask_on = |name: &str, b: &[u8], threads: usize| {
                    let name = dir.path().join(name);
                    std::fs::write(&name, b).expect("written");
                    table(
                        &larmorx_fs_core::env::os_bytes(name.as_os_str()),
                        &head,
                        &wanted,
                        threads,
                    )
                };
                let ask = |name: &str, b: &[u8]| ask_on(name, b, 1);
                let whole = file(code, 1.0, FRAMES as i16, &values);
                let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
                gz.write_all(&whole).expect("packed");
                let gz = gz.finish().expect("packed");
                let voxels = Voxels {
                    extent: EXTENT,
                    frames: FRAMES,
                    kind,
                    bytes: &values,
                };
                let same = Table::new(&voxels, &wanted, 1);
                for (name, b) in [("a.nii", &whole), ("a.nii.gz", &gz)] {
                    for threads in [1, 2, 5] {
                        let own = ask_on(name, b, threads).expect("a table");
                        for p in places.iter().filter(|p| p.inside()) {
                            assert_eq!(
                                own.of(p.voxel),
                                same.of(p.voxel),
                                "{name} {code} {threads}"
                            );
                        }
                    }
                }
                // what is read whole instead: a file cut short, damaged, with a scale, of another size, of another kind
                assert!(ask("a.nii", &whole[..whole.len() - 1]).is_none());
                assert!(ask("a.nii.gz", &gz[..gz.len() / 2]).is_none());
                assert!(ask("a.nii", &file(code, 2.0, FRAMES as i16, &values)).is_none());
                assert!(ask("a.nii", &file(code, 0.0, 34, &values)).is_none());
                assert!(ask("a.nii", &file(64, 0.0, FRAMES as i16, &values)).is_none());
                assert!(ask("a.nii", b"no volume").is_none());
            }
        }
    }
}
