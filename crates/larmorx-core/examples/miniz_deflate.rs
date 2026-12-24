// SPDX-License-Identifier: Apache-2.0
//! Raw deflate data of standard input at a level, for comparisons with miniz itself
//! (`validation/investigations/dcm2niix/compare_deflate.py`): `miniz_deflate LEVEL [PIECE]`, the input
//! given in pieces of so many bytes.

use std::io::{self, Read, Write};

use larmorx_core::miniz::deflate::Deflater;

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1).map(|a| a.parse::<usize>());
    let mut next = |usual: usize| args.next().and_then(Result::ok).unwrap_or(usual);
    let (level, piece) = (next(6) as u32, next(1 << 20).max(1));
    let mut data = Vec::new();
    io::stdin().read_to_end(&mut data)?;
    let mut out = Vec::new();
    let mut deflater = Deflater::new(level);
    for piece in data.chunks(piece) {
        deflater.compress(piece, &mut out);
    }
    deflater.finish(&mut out);
    io::stdout().write_all(&out)
}
