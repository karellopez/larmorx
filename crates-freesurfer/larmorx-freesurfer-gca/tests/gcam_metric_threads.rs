// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A morph's metric and original properties on the run's threads (track A's relay 63:
//! `gcamComputeMetricProperties`, `GCAMcomputeOriginalProperties`, `GCAMcopyNodePositions` on
//! threads; FreeSurfer runs the first on its OpenMP threads): every node's fields (bits) and the
//! count of negative nodes (and, relay 67, the last of them) are those of one thread for 2 to 8
//! threads; with `SHOW_NEG` the lines are those of one thread too.

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_gca::gcam::{
    GCAM_POSITION_INVALID, Gcam, GcamNode, gcam_alloc, gcam_compute_metric_properties,
    gcam_compute_original_properties,
};

/// A seeded generator of plain arithmetic (no transcendental functions).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    /// A number in [-0.5, 0.5) in steps of 1/1024.
    fn small(&mut self) -> f64 {
        (self.next() % 1024) as f64 / 1024.0 - 0.5
    }
}

/// A morph of 13 x 11 x 9 nodes (spacing 2): each node near its grid point, some folded (moved
/// past a neighbour), some with an invalid position (all six positions 0), some with an original
/// area of 0 or below.
fn morph(g: &mut Globals) -> Gcam {
    let mut gc = gcam_alloc(g, &mut Vec::new(), 13, 11, 9).unwrap();
    gc.spacing = 2;
    gc.det = 1.0;
    let mut r = Lcg(0x005e_ed63);
    let (w, h, d) = (gc.width, gc.height, gc.depth);
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                let fold = r.next().is_multiple_of(17);
                let n = gc.node_mut(x, y, z);
                n.origx = f64::from(2 * x);
                n.origy = f64::from(2 * y);
                n.origz = f64::from(2 * z);
                n.x = n.origx + r.small() * if fold { 6.0 } else { 0.8 };
                n.y = n.origy + r.small() * 0.8;
                n.z = n.origz + r.small() * 0.8;
                n.label = (r.next() % 60) as i32;
                n.orig_area = match r.next() % 23 {
                    0 => 0.0,
                    1 => -1.0,
                    _ => 8.0,
                };
                if r.next().is_multiple_of(29) {
                    *n = GcamNode {
                        invalid: GCAM_POSITION_INVALID,
                        ..GcamNode::default()
                    };
                }
            }
        }
    }
    gc
}

/// The negative nodes' count and the last of them (`Gxneg`, `Gyneg`, `Gzneg`).
type Neg = (i32, (i32, i32, i32));

fn run(
    threads: usize,
    show_neg: bool,
    original: bool,
    nans: bool,
) -> (Vec<GcamNode>, Neg, Vec<u8>) {
    let mut g = Globals::new(UpstreamDefects::Fix);
    g.threads = threads;
    let mut env = Environment::default();
    if show_neg {
        env.set("SHOW_NEG", "1");
    }
    let mut gc = morph(&mut g);
    if nans {
        with_nans(&mut gc);
    }
    let (mut o, mut e) = (Vec::new(), Vec::new());
    if original {
        gcam_compute_original_properties(&mut g, &mut o, &mut e, &env, &mut gc).unwrap();
    } else {
        gcam_compute_metric_properties(&mut g, &mut o, &mut e, &env, &mut gc).unwrap();
    }
    // the count and the last negative node (`Gxneg`, `Gyneg`, `Gzneg`; relay 67)
    let neg = (gc.neg, g.gcam_neg_node);
    (gc.nodes, neg, o)
}

/// Some positions made NaN (quiet and signalling, either sign, with payloads) or infinite, from
/// their bits (relay 67: the metric's plain arithmetic computes a NaN volume again with SSE's
/// NaNs).
fn with_nans(gc: &mut Gcam) {
    let bad = [
        f64::from_bits(0x7ff0_0000_0000_0001),
        f64::from_bits(0xfff8_0000_0000_1234),
        f64::from_bits(0x7ff4_0000_0000_0000),
        f64::from_bits(0x7ff0_0000_0000_0000),
        f64::from_bits(0xfff0_0000_0000_0000),
        f64::from_bits(0x47ef_ffff_e000_0000),
    ];
    let mut r = Lcg(0x00ba_d0ff);
    for (i, n) in gc.nodes.iter_mut().enumerate() {
        if r.next().is_multiple_of(7) {
            let v = bad[i % bad.len()];
            match (i / bad.len()) % 3 {
                0 => n.x = v,
                1 => n.y = v,
                _ => n.z = v,
            }
        }
    }
}

/// The areas' bits, the validity marks and the count and last negative node.
fn area_bits(nodes: &[GcamNode]) -> Vec<[u32; 4]> {
    nodes
        .iter()
        .map(|n| {
            [
                n.area.to_bits(),
                n.area1.to_bits(),
                n.area2.to_bits(),
                n.invalid as u32,
            ]
        })
        .collect()
}

#[test]
fn nan_and_infinite_positions_give_sse_bits_on_every_path() {
    let (sse_path, neg, _) = run(1, true, false, true);
    assert!(
        sse_path.iter().any(|n| n.area1.is_nan()),
        "the morph makes NaN areas"
    );
    for t in [1, 2, 3, 8] {
        let (nodes, n, _) = run(t, false, false, true);
        assert_eq!(n, neg, "{t} threads");
        assert_eq!(area_bits(&nodes), area_bits(&sse_path), "{t} threads");
    }
}

#[test]
fn the_metric_properties_with_show_neg_are_those_without() {
    // relay 67: SHOW_NEG keeps the node-by-node loop, the rest goes through the columns' loop
    for original in [false, true] {
        let (with, n1, _) = run(1, true, original, false);
        let (without, n2, _) = run(1, false, original, false);
        assert_eq!(n1, n2);
        assert!(with == without);
    }
}

#[test]
fn the_metric_properties_have_one_answer_for_any_thread_count() {
    for original in [false, true] {
        for show_neg in [false, true] {
            let (one, neg, lines) = run(1, show_neg, original, false);
            assert!(neg.0 > 0, "the morph has negative nodes");
            assert!(original || neg.1.0 >= 0, "the last negative node is kept");
            assert_eq!(lines.is_empty(), !show_neg);
            for t in [2, 3, 5, 8] {
                let (nodes, n, l) = run(t, show_neg, original, false);
                assert_eq!(n, neg, "{t} threads");
                assert_eq!(l, lines, "{t} threads");
                // bits, not values: the areas compared as stored
                let bits = |v: &[GcamNode]| -> Vec<[u32; 7]> {
                    v.iter()
                        .map(|n| {
                            [
                                n.area.to_bits(),
                                n.area1.to_bits(),
                                n.area2.to_bits(),
                                n.orig_area.to_bits(),
                                n.orig_area1.to_bits(),
                                n.orig_area2.to_bits(),
                                n.invalid as u32,
                            ]
                        })
                        .collect()
                };
                assert_eq!(bits(&nodes), bits(&one), "{t} threads");
                assert!(nodes == one, "{t} threads: the other fields");
            }
        }
    }
}
