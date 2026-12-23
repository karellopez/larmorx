// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The random shares FreeSurfer's `mris_expand -tmap random` wrote (an MGH file of one `float` per vertex, no
//! averages, no bounds), against those the port draws: the seed looked for among those `PDFtodSeed` (`tv_sec +
//! tv_usec`) can have given between two seconds
//! (`validation/investigations/freesurfer-mris-expand-probe/random_map.py --numbers`).
//!
//! `fs_expand_random <map.mgh> <mean> <deviation> <first second> <last second>`

use larmorx_core::defects::UpstreamDefects;
use larmorx_core::ranlux::Ranlux;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let bytes = std::fs::read(&a[0]).expect("the map");
    let n = i32::from_be_bytes(bytes[4..8].try_into().expect("a width")) as usize;
    let theirs: Vec<f32> = bytes[284..284 + 4 * n]
        .chunks_exact(4)
        .map(|b| f32::from_be_bytes(b.try_into().expect("4 bytes")))
        .collect();
    // (the program's own mean and deviation are `float`s)
    let number = |k: usize| f64::from(a[k].parse::<f64>().expect("a number") as f32);
    let (mean, sd) = (number(1), number(2));
    let second = |k: usize| a[k].parse::<u64>().expect("a second");
    for seed in second(3)..=second(4) + 1_000_000 {
        let mut rng = Ranlux::new(seed, UpstreamDefects::Reproduce);
        let mut draw = || (rng.gaussian(sd).expect("a draw") + mean) as f32;
        if draw() != theirs[0] {
            continue;
        }
        // (a vertex without thickness is left out: drawn for all the same, written as 0)
        let right = |&&t: &&f32| {
            let d = draw();
            d == t || t == 0.0
        };
        let same = 1 + theirs[1..].iter().take_while(right).count();
        println!("seed {seed}: {same} of {n} numbers the same");
        if same == n {
            return;
        }
    }
    println!("no seed gives these numbers");
    std::process::exit(1);
}
