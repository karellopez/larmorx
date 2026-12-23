// SPDX-License-Identifier: Apache-2.0
//! fs.io parts 30 and 31 (`specs/freesurfer-io.md` §134 and §136): each defect in both modes, and what the probe does
//! not reach (§137.5): long names, several threads, volumes of other formats read whole.

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::mri::{Mri, VolGeom, types};
use larmorx_fs_core::{Environment, Process};

#[derive(Clone, Default)]
struct Buf(Arc<Mutex<Vec<u8>>>);

impl Write for Buf {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("buffer").extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Buf {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().expect("buffer")).into_owned()
    }
}

fn proc(mode: UpstreamDefects) -> (Process, Buf, Buf) {
    let (o, e) = (Buf::default(), Buf::default());
    let p = Process::new(
        Environment::new(),
        mode,
        Box::new(o.clone()),
        Box::new(e.clone()),
    );
    (p, o, e)
}

fn noted(p: &Process, id: &str) -> bool {
    p.notices().as_slice().iter().any(|n| n.defect.id == id)
}

/// A folder of the test's own.
struct Dir(std::path::PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("larmorx-io30-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("the test's folder");
        Dir(d)
    }
    fn name(&self, n: &str) -> Vec<u8> {
        format!("{}/{n}", self.0.to_string_lossy()).into_bytes()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A float volume whose voxel `i` is `i`, but for the ones given.
fn floats(p: &mut Process, extent: [i32; 3], frames: i32, odd: &[(usize, f32)]) -> Mri {
    let [w, h, d] = extent;
    let mut m = p
        .mri_alloc_sequence(w, h, d, types::FLOAT, frames)
        .expect("a volume");
    let v = m.voxels.as_mut().expect("voxels").as_chunks_mut::<4>().0;
    for (i, x) in v.iter_mut().enumerate() {
        *x = (i as f32).to_le_bytes();
    }
    for &(i, x) in odd {
        v[i] = x.to_le_bytes();
    }
    m
}

fn values(m: &Mri) -> Vec<f32> {
    let v = m.voxels.as_ref().expect("voxels");
    v.as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect()
}

/// Every count of threads: the same count, the same voxel named (FS-841), every such voxel 0; one line in a process.
#[test]
fn fs841_the_first_voxel_of_the_walk_is_named() {
    let (w, h) = (90, 80);
    // the first in x, then y, z and the frame: not the first in memory
    let at = |x: usize, y: usize, z: usize, f: usize| ((f * 50 + z) * h + y) * w + x;
    let odd = [
        (at(5, 0, 0, 0), f32::NAN),
        (at(4, 70, 3, 1), f32::INFINITY),
        (at(4, 70, 9, 0), -f32::NAN),
        (at(80, 1, 1, 1), f32::NEG_INFINITY),
    ];
    for mode in [Fix, Reproduce] {
        for threads in [1, 3, 8] {
            let (mut p, o, e) = proc(mode);
            p.set_io_threads(threads);
            let mut m = floats(&mut p, [w as i32, h as i32, 50], 2, &odd);
            m.geom.fname = b"a/b.mgz".to_vec();
            p.mri_remove_nans(&mut m);
            assert_eq!(o.text(), "NaN found at voxel (4, 70, 3, 1)\n");
            assert!(
                e.text()
                    .contains("WARNING: 4 NaNs found in volume a/b.mgz...\n")
            );
            assert!(noted(&p, "FS-841"));
            let v = values(&m);
            assert!(odd.iter().all(|&(i, _)| v[i].to_bits() == 0));
            assert!(
                v.iter()
                    .enumerate()
                    .all(|(i, &x)| x == i as f32 || x == 0.0)
            );
            // a second volume: the count alone
            let mut m = floats(&mut p, [2, 2, 2], 1, &[(3, f32::NAN)]);
            p.mri_remove_nans(&mut m);
            assert_eq!(o.text().lines().count(), 1);
            assert!(e.text().contains("WARNING: 1 NaNs found in volume ...\n"));
        }
    }
}

#[test]
fn the_environment_keeps_them_and_a_copy_leaves_the_volume() {
    let (mut p, _, e) = proc(Fix);
    let m = floats(&mut p, [3, 2, 1], 1, &[(1, f32::NAN)]);
    let out = p.mri_without_nans(&m).expect("no end").expect("a volume");
    assert!(values(&m)[1].is_nan() && values(&out)[1] == 0.0);
    p.env.set(b"FS_LEAVE_NANS", b"");
    let out = p.mri_without_nans(&m).expect("no end").expect("a volume");
    assert!(values(&out)[1].is_nan());
    assert_eq!(e.text().matches("WARNING: 1 NaNs").count(), 2);
    assert!(!noted(&p, "FS-841"), "one column");
    // of a complex voxel the real part alone
    let mut m = p
        .mri_alloc_sequence(2, 1, 1, types::FLOAT_COMPLEX, 1)
        .expect("a volume");
    let v = m.voxels.as_mut().expect("voxels");
    v[4..8].copy_from_slice(&f32::NAN.to_le_bytes());
    p.mri_remove_nans(&mut m);
    assert!(values(&m)[1].is_nan());
    assert_eq!(e.text().matches("NaNs found").count(), 2);
}

/// A volume of every format this library writes, read whole by a pattern and by its name.
#[test]
fn volumes_read_whole() {
    let d = Dir::new("whole");
    for ext in ["mgz", "mgh", "nii", "nii.gz"] {
        for threads in [1, 4] {
            let (mut p, _, e) = proc(Fix);
            p.set_io_threads(threads);
            let mut m = floats(&mut p, [70, 80, 60], 2, &[(77, f32::NAN)]);
            let name = d.name(&format!("v-{ext}.{ext}"));
            assert_eq!(p.mri_write(&mut m, &name, -1), Ok(0));
            let got = p.mri_read_whole(&name).expect("no end").expect("a volume");
            let mut want = values(&m);
            want[77] = 0.0;
            assert!(values(&got) == want, "{ext}");
            let by = p
                .mri_read_whole(&d.name(&format!("*-{ext}.*")))
                .expect("no end");
            let by = by.expect("a volume");
            assert!(values(&by) == want && by.geom.fname == name, "{ext}");
            assert_eq!(e.text().matches("WARNING: 1 NaNs").count(), 2, "{ext}");
            // a frame with a voxel that is not finite anywhere in the volume is refused
            assert!(p.mri_read_whole_frame(&name, 1).expect("no end").is_none());
            assert!(
                e.text()
                    .contains("nan_inf_check(): NaN at voxel 7, 1, 0, 0")
            );
        }
    }
}

#[test]
fn fs1489_a_frame_below_minus_one() {
    let d = Dir::new("1489");
    for mode in [Fix, Reproduce] {
        let (mut p, _, e) = proc(mode);
        let mut m = floats(&mut p, [2, 2, 2], 2, &[]);
        let name = d.name("a.mgh");
        assert_eq!(p.mri_write(&mut m, &name, -1), Ok(0));
        assert!(p.mri_read_whole_frame(&name, -2).expect("no end").is_none());
        assert!(
            e.text()
                .contains("mri_read(): frame (-2) is less than zero\n")
        );
        assert!(noted(&p, "FS-1489"));
        let one = p
            .mri_read_whole_frame(&name, 1)
            .expect("no end")
            .expect("a frame");
        assert_eq!(values(&one)[0], 8.0);
        // the name's own frame takes its place
        let by = [&name[..], b"#0"].concat();
        let one = p
            .mri_read_whole_frame(&by, -2)
            .expect("no end")
            .expect("a frame");
        assert_eq!(values(&one)[0], 0.0);
    }
}

#[test]
fn fs249_a_long_pattern_is_used_whole() {
    let d = Dir::new("249");
    for mode in [Fix, Reproduce] {
        let (mut p, _, _) = proc(mode);
        let mut m = floats(&mut p, [2, 2, 2], 1, &[]);
        assert_eq!(p.mri_write(&mut m, &d.name("a.mgh"), -1), Ok(0));
        let long = d.name(&format!("{}a*.mgh", "./".repeat(600)));
        let found = p.mri_read_whole(&long).expect("no end").is_some();
        // macOS refuses a path of more than 1,024 bytes (its PATH_MAX): nothing is found there
        assert_eq!(found, !cfg!(target_os = "macos"));
        assert!(noted(&p, "FS-249"));
    }
}

#[test]
fn fs842_more_command_lines_than_a_volume_holds() {
    for mode in [Fix, Reproduce] {
        let (mut p, _, e) = proc(mode);
        let mut m = floats(&mut p, [1, 1, 1], 1, &[]);
        for i in 0..1001 {
            assert!(!noted(&p, "FS-842"));
            p.mri_add_command_line(&mut m, format!("line {i}\0 no more").as_bytes());
        }
        assert!(noted(&p, "FS-842"));
        assert_eq!(m.cmdlines.len(), 1001);
        assert_eq!(m.cmdlines[1000], b"line 1000");
        assert!(e.text().contains("since max cmds (1000) has been reached"));
    }
}

#[test]
fn fs12_and_fs17_widths_that_are_no_int() {
    let g = |y: f32| VolGeom {
        valid: 1,
        width: 256,
        height: 256,
        depth: 256,
        xsize: 1.0,
        ysize: y,
        zsize: 1.0,
        ras_good_flag: 1,
        ..VolGeom::default()
    };
    for (mode, least, right) in [(Fix, 256, 256), (Reproduce, 256, 256)] {
        let (mut p, _, _) = proc(mode);
        assert_eq!(p.mri_find_min_size(&g(f32::NAN)).1, least);
        assert!(noted(&p, "FS-12"));
        assert_eq!(p.mri_find_right_size(&g(1.0), f32::NAN), right);
        assert!(noted(&p, "FS-17"));
    }
    let (mut p, _, e) = proc(Fix);
    assert_eq!(p.mri_find_right_size(&g(1.0), 0.0), i32::MAX);
    assert!(
        e.text()
            .contains("The resulting volume will have 2147483647 slices.\n")
    );
    let (mut p, _, e) = proc(Reproduce);
    assert_eq!(p.mri_find_right_size(&g(1.0), 0.0), 256);
    assert_eq!(e.text(), "");
}
