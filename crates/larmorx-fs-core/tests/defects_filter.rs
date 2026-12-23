// SPDX-License-Identifier: Apache-2.0
//! fs.filter's rules that the open probe does not reach (`specs/freesurfer-filter.md` §41.5, §42.5, §44): more than 32,767
//! segments (FS-577), a volume too wide for 16-bit coordinates (FS-581), a median over a window of even width
//! (FS-1217), the largest segment's scan against the plain one's, the masked smoothing (FS-552), the regions grown from a voxel
//! (FS-561), the Talairach origin of the windows; and that a filter's plain and its careful path agree.

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::filter::normalize::NormInfo;
use larmorx_fs_core::mri::xform::{MincTransform, TransformKind};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Environment, Process, Stop};

#[derive(Clone, Default)]
struct Text(Arc<Mutex<Vec<u8>>>);

impl Write for Text {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("the text").extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn proc(mode: UpstreamDefects) -> (Process, Text, Text) {
    let (o, e) = (Text::default(), Text::default());
    let p = Process::new(
        Environment::new(),
        mode,
        Box::new(o.clone()),
        Box::new(e.clone()),
    );
    (p, o, e)
}

fn text(p: &mut Process, t: &Text) -> String {
    p.flush();
    String::from_utf8_lossy(&t.0.lock().expect("the text")).into_owned()
}

fn noted(p: &Process, id: &str) -> bool {
    p.notices().as_slice().iter().any(|n| n.line().contains(id))
}

/// A volume whose voxel `(x, y, z)` holds `v(x, y, z)`.
fn volume(p: &mut Process, n: [i32; 3], kind: i32, v: impl Fn(i32, i32, i32) -> f32) -> Mri {
    let mut m = p
        .mri_alloc_sequence(n[0], n[1], n[2], kind, 1)
        .expect("a volume");
    for z in 0..n[2] {
        for y in 0..n[1] {
            for x in 0..n[0] {
                p.mri_set_vox_val(&mut m, x, y, z, 0, v(x, y, z), 0)
                    .expect("a voxel");
            }
        }
    }
    m
}

fn values(p: &mut Process, m: &Mri) -> Vec<f32> {
    let g = &m.geom;
    let mut out = Vec::new();
    for z in 0..g.depth {
        for y in 0..g.height {
            for x in 0..g.width {
                out.push(p.mri_get_vox_val(m, x, y, z, 0, 0).expect("a voxel"));
            }
        }
    }
    out
}

/// FS-577: lone voxels fill the first 32,768 slots; a bar scanned after them has a number that 16 bits hold as a negative
/// one, so no voxel of it sees the one before and each becomes a segment of its own. By default it is one.
#[test]
fn fs577_segments_past_sixteen_bits() {
    let mut counts = Vec::new();
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        // a checkerboard of 65,536 voxels: 32,768 lone ones; then an empty slice and a bar
        let m = volume(&mut p, [64, 64, 18], types::UCHAR, |x, y, z| {
            let lone = z < 16 && (x + y + z) % 2 == 0;
            let bar = z == 17 && y == 3 && (10..15).contains(&x);
            f32::from(u8::from(lone || bar))
        });
        let s = p.mri_segment(&m, 1.0, 1.0).expect("no end");
        assert!(noted(&p, "FS-577"));
        counts.push(s.nsegments);
        assert_eq!(
            s.segments[32_768].voxels.len(),
            if mode == Fix { 5 } else { 1 }
        );
    }
    assert_eq!(counts, [32_769, 32_773]);
}

/// FS-581: coordinates beyond 16 bits: refused in both modes.
#[test]
fn fs581_a_volume_too_wide() {
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        let m = volume(&mut p, [32_769, 1, 1], types::UCHAR, |_, _, _| 1.0);
        assert_eq!(p.mri_segment(&m, 1.0, 1.0).expect("no end").nsegments, 0);
        assert!(noted(&p, "FS-581"));
    }
}

/// The largest segment's scan is the plain one's without the segments of less than a hundredth of its voxels.
#[test]
fn the_largest_segment() {
    let (mut p, _, _) = proc(Fix);
    let m = volume(&mut p, [30, 21, 17], types::FLOAT, |x, y, z| {
        let h = (x * 7 + y * 13 + z * 5 + x * y) % 11;
        if (4..20).contains(&x) && (4..15).contains(&y) && z > 5 {
            3.5
        } else if h == 0 {
            2.75
        } else {
            0.5
        }
    });
    let mut plain = p.mri_segment(&m, 2.0, 9.0).expect("no end");
    plain.remove_small((0.01 * f64::from(plain.max_area())) as i32);
    let largest = p.mri_max_segment(&m, 2.0, 9.0).expect("no end");
    assert_eq!(plain.nsegments, largest.nsegments);
    for (a, b) in plain.segments.iter().zip(&largest.segments) {
        assert_eq!((&a.voxels, a.area), (&b.voxels, b.area));
    }
}

/// FS-1217: a window of even width sorts values it never sampled: 0 in both modes.
#[test]
fn fs1217_a_median_of_an_even_window() {
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        let m = volume(&mut p, [9, 9, 9], types::UCHAR, |_, _, _| 100.0);
        // four places of 16 values: nine are sampled, seven are 0, so the eighth is 100
        assert_eq!(
            p.mri_plane_median(&m, 0, [4.0; 3], 4).expect("no end"),
            100.0
        );
        assert!(noted(&p, "FS-1217"));
        // sixteen of 36: the middle one was never sampled
        let small = volume(&mut p, [3, 3, 3], types::UCHAR, |_, _, _| 100.0);
        assert_eq!(
            p.mri_plane_median(&small, 0, [1.0; 3], 2).expect("no end"),
            0.0
        );
    }
}

/// The masked smoothing: zeros outside the mask, a constant kept inside it; FS-552: a target of another size ends the call.
#[test]
fn the_masked_smoothing() {
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        let mut m = volume(&mut p, [12, 11, 10], types::FLOAT, |_, _, _| 64.0);
        let mut mask = volume(&mut p, [12, 11, 10], types::UCHAR, |x, y, _| {
            f32::from(u8::from((3..9).contains(&x) && y > 2))
        });
        let VolOut::New(out) = p
            .mri_masked_gaussian_smooth(&mut m, Some(&mut mask), 1.5, Dst::New, 2)
            .expect("no end")
        else {
            panic!("no volume");
        };
        for (v, on) in values(&mut p, &out).into_iter().zip(values(&mut p, &mask)) {
            assert!(
                if on == 0.0 {
                    v == 0.0
                } else {
                    (v - 64.0).abs() < 1e-3
                },
                "{v}"
            );
        }
        let mut other = volume(&mut p, [12, 11, 9], types::FLOAT, |_, _, _| 0.0);
        let r =
            p.mri_masked_gaussian_smooth(&mut m, Some(&mut mask), 1.5, Dst::Given(&mut other), 1);
        assert_eq!(r.err(), Some(Stop::Exit(252)));
        assert!(noted(&p, "FS-552"));
    }
}

/// A region grown from a voxel: by faces, or by faces and edges; FS-561: a label its volume holds as 0.
#[test]
fn a_region_grown() {
    let (mut p, _, _) = proc(Fix);
    let m = volume(&mut p, [6, 6, 6], types::UCHAR, |x, y, z| {
        f32::from(u8::from((x == y && z < 3) || (x == 5 && y == 0)))
    });
    for (edges, size) in [(false, 3), (true, 18)] {
        let mut labels = volume(&mut p, [6, 6, 6], types::INT, |_, _, _| 0.0);
        let f = p
            .grass_fire(&m, &mut labels, 4, [2, 2, 1], edges)
            .expect("no end")
            .expect("a region");
        assert_eq!(f.size, size);
        assert_eq!(f.bounds[2], [0, 2]);
        assert_eq!(
            values(&mut p, &labels)
                .iter()
                .filter(|v| **v == 4.0)
                .count(),
            size as usize
        );
    }
    let mut labels = volume(&mut p, [6, 6, 6], types::UCHAR, |_, _, _| 0.0);
    assert!(
        p.grass_fire(&m, &mut labels, -3, [2, 2, 1], true)
            .expect("no end")
            .is_none()
    );
    assert!(noted(&p, "FS-561"));
}

/// The windows around the Talairach origin of a volume with a transform: the identity puts it at the voxel of the scanner's origin.
#[test]
fn the_windows_of_a_volume_with_a_transform() {
    let (mut p, _, e) = proc(Fix);
    let mut m = volume(&mut p, [32, 40, 48], types::UCHAR, |_, _, _| 60.0);
    let mut t = [0f64; 16];
    for k in 0..4 {
        t[5 * k] = 1.0;
    }
    m.transform = Some(MincTransform {
        kind: TransformKind::Linear,
        inverse_flag: false,
        linear: t,
        inverse: t,
    });
    let mut info = NormInfo::default();
    assert_eq!(
        p.mri_norm_init(&m, &mut info, 0, 0, 0, 0, 0.0)
            .expect("no end"),
        0
    );
    let errors = text(&mut p, &e);
    assert!(errors.starts_with("talairach transform\n"), "{errors}");
    assert!(errors.contains("INFO: Modifying talairach volume c_(r,a,s) based on average_305"));
    // the volume's centre is the scanner's origin: voxel (16, 20, 24); 14 windows of 10 voxels, 5 apart, above it
    let first = &info.regions[0];
    assert_eq!([first.x, first.y, first.z], [16 - 60, 20 - 14 * 5, 24 - 84]);
    assert_eq!(info.regions.len(), 23);
}

/// Volumes of shorts take the careful path of every filter, bytes and floats the fast one: the same values, the same
/// answers.
#[test]
fn two_paths_one_answer() {
    let (mut p, _, _) = proc(Fix);
    let n = [23, 19, 14];
    let v = |x: i32, y: i32, z: i32| ((x * x * 3 + y * 17 + z * 29 + x * y * z) % 151) as f32;
    let mut a = volume(&mut p, n, types::UCHAR, v);
    let mut b = volume(&mut p, n, types::SHORT, v);
    let mut both =
        |p: &mut Process,
         what: &str,
         f: &mut dyn FnMut(&mut Process, &mut Mri, usize) -> Result<VolOut, Stop>| {
            let mut one = None;
            for m in [&mut a, &mut b] {
                for threads in [1, 4] {
                    let VolOut::New(r) = f(p, m, threads).expect("no end") else {
                        panic!("{what}: no volume");
                    };
                    let r: Vec<u32> = values(p, &r).into_iter().map(f32::to_bits).collect();
                    assert_eq!(*one.get_or_insert_with(|| r.clone()), r, "{what}");
                }
            }
        };
    both(&mut p, "smooth", &mut |p, m, t| {
        p.mri_gaussian_smooth(m, 1.3, 1, Dst::New, t)
    });
    both(&mut p, "mean", &mut |p, m, t| p.mri_mean(m, Dst::New, 5, t));
    both(&mut p, "sobel", &mut |p, m, t| {
        p.mri_sobel(m, None, None, t)
            .map(|m| m.map_or(VolOut::Nothing, VolOut::New))
    });
    both(&mut p, "distance", &mut |p, m, _| {
        p.mri_distance_transform(m, Dst::New, 100, 8.0, 1, None)
    });
    both(&mut p, "islands", &mut |p, m, t| {
        p.mri_remove_volume_islands(m, 60.0, 2, Dst::New, t)
    });
    both(&mut p, "intensity labels", &mut |p, m, _| {
        p.mri_intensity_segmentation(m, Dst::New, 40.0, 140.0, 100.0)
    });
}

/// A probability of exactly the single-precision 0.7 lies below the double 0.7: the voxel is searched at more scales
/// (observed: three such volumes on the open probe, one line of a seeded brain).
#[test]
fn a_probability_of_just_seven_tenths() {
    let v: [u8; 27] = [
        89, 115, 110, 89, 89, 89, 88, 101, 89, 89, 89, 110, 110, 99, 88, 89, 115, 115, 113, 88, 88,
        113, 107, 88, 115, 120, 103,
    ];
    let labels: [u8; 27] = [
        1, 255, 255, 1, 1, 1, 1, 255, 1, 1, 1, 255, 255, 1, 1, 1, 255, 255, 255, 1, 1, 255, 255, 1,
        255, 255, 255,
    ];
    let (mut p, out, _) = proc(Fix);
    let at = |x: i32, y: i32, z: i32| (z * 9 + y * 3 + x) as usize;
    let m = volume(&mut p, [3; 3], types::UCHAR, |x, y, z| {
        v[at(x, y, z)].into()
    });
    let mut l = volume(&mut p, [3; 3], types::UCHAR, |x, y, z| {
        labels[at(x, y, z)].into()
    });
    p.mri_reclassify(&m, &mut l, Dst::Other, 90.0, 100.0, 3, 1)
        .expect("no end");
    assert!(text(&mut p, &out).contains("       1 multi-scale searches"));
}

/// A lower limit that is no number: no plane is at or below it, so the voxels it would make gray are decided by the brightest
/// planes (bytes are asked from the voxel outwards, which such a limit must not end).
#[test]
fn plane_labels_with_a_limit_that_is_none() {
    let (mut p, _, _) = proc(Reproduce);
    let n = [15; 3];
    let m = volume(
        &mut p,
        n,
        types::UCHAR,
        |x, _, _| if x < 7 { 60.0 } else { 90.0 },
    );
    let mut count = |lo: f32| {
        let mut l = volume(&mut p, n, types::UCHAR, |_, _, _| 128.0);
        let VolOut::New(r) = p
            .mri_plane_curve_segment(&m, &mut l, 5, 3.0, 80.0, lo, 1)
            .expect("no end")
        else {
            panic!("a new volume")
        };
        let v = r.voxels.expect("voxels");
        v.iter().filter(|b| **b == 255).count()
    };
    // at the edge the bright side is nearer than any gray plane
    let (none, some) = (count(f32::NAN), count(70.0));
    assert!(none > some && some > 1000, "{none} {some}");
}

/// A window of seven rows has its middle half a row lower than a whole number (observed).
#[test]
fn a_window_of_an_odd_height() {
    use larmorx_fs_core::mri::Region;
    let (mut p, _, _) = proc(Fix);
    let mut h = p.histo_alloc(200).expect("a histogram");
    for i in 0..200 {
        h.bins[i] = i as f32;
        h.counts[i] = (-((i as f32 - 110.0) / 6.0).powi(2)).exp() * 1000.0;
    }
    let r = Region {
        x: 0,
        y: 10,
        z: 0,
        dx: 9,
        dy: 7,
        dz: 9,
    };
    let mut mni = NormInfo {
        windows_above: 14,
        windows_below: 9,
        white_matter: 110,
        sigma: 2.0,
        max_gradient: 1.0,
        regions: (0..23).map(|k| Region { y: 10 + 7 * k, ..r }).collect(),
        histograms: vec![h; 23],
    };
    let (mut at, mut factor) = (Vec::new(), Vec::new());
    let n = p
        .mri_norm_find_peaks(&mut mni, &mut at, &mut factor)
        .expect("no end");
    assert!(n > 0);
    assert_eq!(at[0], 13.5);
}

/// The soap bubble and the Voronoi diagram on rows longer than the blocks of 64 and 16 voxels they are worked on in: the same bits on every
/// number of threads, with every vector width and for one pass at a time (its answers beside FreeSurfer's:
/// `validation/investigations/freesurfer-cleanroom-filter/wide_rows.py`).
#[test]
fn the_bubble_on_long_rows() {
    use larmorx_core::wide::{self, Width};
    let n = [150, 7, 9];
    let value =
        |x: i32, y: i32, z: i32| ((x * 7919 + y * 104_729 + z * 1_299_709) % 1000) as f32 / 7.0;
    let marked = |x: i32, y: i32, z: i32| u8::from((x * 31 + y * 17 + z * 101) % 23 == 0 && x > 20);
    for (passes, limit) in [(13, -1.0), (13, 9.0), (4, 1.0)] {
        let mut first: Option<Vec<u8>> = None;
        for width in [Width::Ordinary, Width::Avx2, Width::Avx512] {
            wide::limit(width);
            for threads in [1, 4] {
                let (mut p, _, _) = proc(Fix);
                let mut m = volume(&mut p, n, types::FLOAT, value);
                let mut c = volume(&mut p, n, types::UCHAR, |x, y, z| marked(x, y, z).into());
                p.mri_soap_bubble(&mut m, &mut c, Dst::Src, passes, limit, threads)
                    .expect("no end");
                let got = m.voxels.expect("voxels");
                match &first {
                    None => first = Some(got),
                    Some(f) => assert!(*f == got, "{passes} {limit} {width:?} {threads}"),
                }
            }
        }
        wide::limit(Width::Avx512);
        // the plain loop over the last pass: every voxel between the box's edges the mean of the 27 before
        let (mut p, _, _) = proc(Fix);
        let mut before = volume(&mut p, n, types::FLOAT, value);
        let mut c = volume(&mut p, n, types::UCHAR, |x, y, z| marked(x, y, z).into());
        if limit < 0.0 {
            p.mri_soap_bubble(&mut before, &mut c, Dst::Src, passes - 1, limit, 1)
                .expect("no end");
            let v = values(&mut p, &before);
            let at = |x: i32, y: i32, z: i32| {
                let near = |c: i32, e: i32| c.clamp(0, e - 1);
                v[(near(z, n[2]) * n[1] * n[0] + near(y, n[1]) * n[0] + near(x, n[0])) as usize]
            };
            let after = first.expect("a volume");
            for (i, b) in after.as_chunks::<4>().0.iter().enumerate() {
                let i = i as i32;
                let (x, y, z) = (i % n[0], i / n[0] % n[1], i / n[0] / n[1]);
                // (the passes' box starts at the control points' and grows a voxel a pass)
                if x < 21 {
                    continue;
                }
                let mut sum = 0f32;
                for k in 0..27 {
                    sum += at(x + k % 3 - 1, y + k / 3 % 3 - 1, z + k / 9 - 1);
                }
                let expected = if marked(x, y, z) == 1 {
                    at(x, y, z)
                } else {
                    sum / 27.0
                };
                assert_eq!(f32::from_le_bytes(*b), expected, "{x} {y} {z}");
            }
        }
    }
}
