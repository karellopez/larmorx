// SPDX-License-Identifier: Apache-2.0
//! How small and how fast `larmorx_workbench::deflate` is beside zlib's level 6 (zlib-rs), on files of
//! raw numbers of 4 bytes: `compress real|whole <file> ...`.

use std::io::Write;
use std::time::Instant;

use larmorx_workbench::deflate::{Numbers, zlib};

fn main() {
    let mut args = std::env::args().skip(1);
    let what = match args.next().as_deref() {
        Some("whole") => Numbers::Whole,
        _ => Numbers::Real,
    };
    for name in args {
        let bytes = std::fs::read(&name).expect("a file");
        let n = bytes.len() as f64;
        let best = |f: &dyn Fn() -> Vec<u8>| {
            let mut least = f64::INFINITY;
            let mut size = 0;
            for _ in 0..5 {
                let t = Instant::now();
                size = f().len();
                least = least.min(t.elapsed().as_secs_f64());
            }
            (size as f64 / n, n / least / 1e6)
        };
        let ours = best(&|| zlib(&bytes, what));
        let theirs = best(&|| {
            let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(6));
            e.write_all(&bytes).unwrap();
            e.finish().unwrap()
        });
        let z = zlib(&bytes, what);
        let back = best(&|| {
            let mut out = Vec::with_capacity(bytes.len() + 1);
            flate2::Decompress::new(true)
                .decompress_vec(&z, &mut out, flate2::FlushDecompress::Finish)
                .unwrap();
            assert!(out == bytes);
            out
        });
        println!(
            "{name}: ours {:.4}, {:.0} MB/s; level 6 {:.4}, {:.0} MB/s; read back at {:.0} MB/s",
            ours.0, ours.1, theirs.0, theirs.1, back.1
        );
    }
}
