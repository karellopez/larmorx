// SPDX-License-Identifier: Apache-2.0
//! A series of values per vertex as a GIFTI file, its frames compressed side by side.
//!
//! The file is the one that [`AnyFormat::write_volume`] writes (`specs/freesurfer-surfio.md` §110): its text is made by larmorx's port of
//! gifticlib, without the numbers, and each frame's go into their place. Compressing them is most of the time a series takes: here
//! every thread takes a frame, and by default zlib-rs finds zlib's matches three to six times faster, as in the compressed volumes
//! (`larmorx_fs_core::io`); with `reproduce` the bytes are zlib's own.

use std::io::{BufWriter, Write};

use flate2::{Compress, Compression, FlushCompress};
use larmorx_core::cfmt::Streams;
use larmorx_core::defects::Notices;
use larmorx_core::zlib;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::{Process, Stop, system};
use larmorx_fs_surf::threads::each;
use larmorx_fs_volumes::formats::AnyFormat;
use larmorx_io::gifti::{self as gii, DataArray, Gifti, GiftiImage};

/// zlib-rs's level (that of the compressed volumes).
const LEVEL: u32 = 2;
/// The frames a thread has waiting.
const AHEAD: usize = 4;
/// Where a frame's numbers go in the text without them.
const PLACE: &[u8] = b"<Data/>";

struct Told<'a>(&'a mut Process);

impl Streams for Told<'_> {
    fn out(&mut self, s: &str) {
        self.0.put_out(s.as_bytes());
    }

    fn err(&mut self, s: &str) {
        self.0.put_err(s.as_bytes());
    }
}

/// `MRIwriteType(volume, name, kind)`: the status.
pub(crate) fn write(
    p: &mut Process,
    m: &mut Mri,
    name: &[u8],
    kind: i32,
    threads: usize,
) -> Result<i32, Stop> {
    let row = m.geom.height == 1 && m.geom.depth == 1 && m.geom.width > 0;
    let there = path_of(name).is_dir();
    if kind != ftype::GIFTI || m.nframes < 2 || m.kind != types::FLOAT || !row || there {
        return p.write_volume(m, name, kind);
    }
    let Ok(file) = std::fs::File::create(path_of(name)) else {
        return p.write_volume(m, name, kind);
    };
    let text = text(p, m);
    let mut parts = text
        .windows(PLACE.len())
        .enumerate()
        .filter(|(_, w)| *w == PLACE)
        .map(|(k, _)| k);
    let voxels = m.voxels.as_deref().unwrap_or_default();
    let frames: Vec<&[u8]> = voxels.chunks(4 * m.geom.width as usize).collect();
    let quick = p.mode().fix();
    let mut out = BufWriter::with_capacity(1 << 20, file);
    let mut done = 0;
    let mut written = Ok(());
    for some in frames.chunks(AHEAD * threads.max(1)) {
        let mut made = vec![Vec::new(); some.len()];
        let jobs = some.iter().zip(made.iter_mut()).collect();
        each(threads, jobs, |(frame, to)| {
            *to = base64(&compressed(frame, quick))
        });
        for numbers in made {
            let Some(end) = parts.next() else { break };
            let pieces = [&text[done..end], b"<Data>", &numbers, b"</Data>"];
            for piece in pieces {
                written = written.and_then(|()| out.write_all(piece));
            }
            done = end + PLACE.len();
        }
    }
    // (a disk that is full is not seen by FreeSurfer's writer either)
    let _ = written
        .and_then(|()| out.write_all(&text[done..]))
        .and_then(|()| out.flush());
    Ok(0)
}

/// The file without its numbers.
fn text(p: &mut Process, m: &Mri) -> Vec<u8> {
    let lib = Gifti::new();
    let mut notices = Notices::new(p.mode());
    let mut image = GiftiImage {
        version: Some(b"1.0".to_vec()),
        ..GiftiImage::default()
    };
    let user = system::effective_user();
    let date = p.current_date_time(true);
    let version = Some(gii::GIFTI_VERSION.as_bytes().to_vec());
    let own = [
        (&b"UserName"[..], user),
        (b"Date", Some(date)),
        (b"gifticlib-version", version),
    ];
    for (key, value) in own {
        if let Some(value) = value {
            let meta = &mut image.meta;
            lib.add_to_meta(meta, key, &value, true, &mut Told(p), &mut notices);
        }
    }
    let mut array = DataArray {
        intent: gii::NIFTI_INTENT_TIME_SERIES,
        datatype: gii::NIFTI_TYPE_FLOAT32,
        ind_ord: gii::GIFTI_IND_ORD_ROW_MAJOR,
        num_dim: 1,
        encoding: gii::GIFTI_ENCODING_B64GZ,
        endian: gii::GIFTI_ENDIAN_LITTLE,
        nbyper: 4,
        nvals: i64::from(m.geom.width),
        ..DataArray::default()
    };
    array.dims[0] = m.geom.width;
    let step = sprintf_f64(b"%f", f64::from(m.tr));
    let meta = &mut array.meta;
    lib.add_to_meta(meta, b"TimeStep", &step, true, &mut Told(p), &mut notices);
    image.darray = vec![Some(array); m.nframes as usize];
    image.num_da = m.nframes;
    let made = lib.write_to_bytes(&image, false, &mut Told(p), &mut notices);
    for n in notices.into_vec() {
        p.note(n.defect, n.detail);
    }
    made
}

/// The zlib stream of a frame.
fn compressed(data: &[u8], quick: bool) -> Vec<u8> {
    if !quick {
        let mut to = vec![0; zlib::compress_bound(data.len() as u64) as usize];
        let (_, n) = zlib::compress2(&mut to, data, gii::GZ_DEFAULT_COMPRESSION);
        to.truncate(n);
        return to;
    }
    let mut to = Vec::with_capacity(data.len() + data.len() / 256 + 64);
    let mut stream = Compress::new(Compression::new(LEVEL), true);
    let ended = stream.compress_vec(data, &mut to, FlushCompress::Finish);
    ended.expect("deflate into room enough has no error");
    to
}

/// Every pair of Base64's letters, by 12 bits.
static PAIRS: [[u8; 2]; 4096] = {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut to = [[0; 2]; 4096];
    let mut k = 0;
    while k < 4096 {
        to[k] = [LETTERS[k >> 6], LETTERS[k & 63]];
        k += 1;
    }
    to
};

fn base64(data: &[u8]) -> Vec<u8> {
    let (threes, rest) = data.as_chunks::<3>();
    let mut to = vec![b'='; data.len().div_ceil(3) * 4];
    let (fours, _) = to.as_chunks_mut::<4>();
    let four = |[a, b, c]: [u8; 3]| {
        let v = usize::from(a) << 16 | usize::from(b) << 8 | usize::from(c);
        let ([a, b], [c, d]) = (PAIRS[v >> 12], PAIRS[v & 4095]);
        [a, b, c, d]
    };
    for (t, from) in fours.iter_mut().zip(threes) {
        *t = four(*from);
    }
    if let Some(last) = fours.last_mut().filter(|_| !rest.is_empty()) {
        let mut three = [0; 3];
        three[..rest.len()].copy_from_slice(rest);
        let made = four(three);
        last[..=rest.len()].copy_from_slice(&made[..=rest.len()]);
    }
    to
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_as_gifticlib_has_them() {
        let data: Vec<u8> = (0..1000u32).map(|k| (k * k / 7) as u8).collect();
        for n in [0, 1, 2, 3, 4, 5, 6, 767, 768, 769, 1000] {
            assert_eq!(base64(&data[..n]), gii::write::base64(&data[..n]), "{n}");
        }
    }

    #[test]
    fn a_stream_holds_its_data() {
        let data: Vec<u8> = (0..40_000u32)
            .flat_map(|k| ((k % 97) as f32).to_le_bytes())
            .collect();
        for quick in [true, false] {
            let stream = compressed(&data, quick);
            let mut to = vec![0; data.len() + 1];
            let mut d = flate2::Decompress::new(true);
            let end = d.decompress(&stream, &mut to, flate2::FlushDecompress::Finish);
            assert_eq!(end.unwrap(), flate2::Status::StreamEnd);
            assert!(to[..data.len()] == data[..] && d.total_out() == data.len() as u64);
        }
    }
}
