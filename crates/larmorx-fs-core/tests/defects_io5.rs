// SPDX-License-Identifier: Apache-2.0
//! fs.io part 5's defects (`specs/freesurfer-io.md` §39.4) in both modes, for what is built so far
//! (§35's mosaics, §36's writers), and what the probe does not reach (§39.5): FS-229's divisions,
//! `CheckMosaic`'s first and last lines, FS-247's complex matrix, the writers' failures. Files in a
//! temporary folder of each test's own, named by absolute paths.

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::maths::matrix::{MATRIX_COMPLEX, MATRIX_REAL, Matrix};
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

/// A folder of the test's own, emptied.
struct Dir(std::path::PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let d =
            std::env::temp_dir().join(format!("larmorx-defects-io5-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("the test's folder");
        Dir(d)
    }
    fn name(&self, n: &str) -> Vec<u8> {
        self.0.join(n).to_string_lossy().into_owned().into_bytes()
    }
    fn read(&self, n: &str) -> Vec<u8> {
        std::fs::read(self.0.join(n)).expect("written")
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn le(b: &[u8], i: usize) -> i32 {
    i32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]])
}

fn dbl(b: &[u8], off: usize) -> f64 {
    f64::from_le_bytes(b[off..off + 8].try_into().expect("8 bytes"))
}

#[test]
fn fs229_mosaic_divisions() {
    for mode in [Fix, Reproduce] {
        let (mut p, _, e) = proc(mode);
        let m = p.vol_ss2_mos_ss(1, 1, 1, 0, 3, 32, 9);
        assert_eq!((m.ret, m.out), (1, None));
        assert!(noted(&p, "FS-229"));
        assert_eq!(
            e.text(),
            "ERROR: VolSS2MosSS: the image (0 x 3) cannot tile the mosaic (32 x 9)\n"
        );
        // a mosaic of no columns: ncmos / ncvol is 0
        let (mut p, _, _) = proc(mode);
        assert_eq!(p.vol_ss2_mos_ss(1, 1, 1, 8, 3, 0, 9).ret, 1);
        assert!(noted(&p, "FS-229"));
        let (mut p, _, _) = proc(mode);
        assert_eq!(p.vol_ss2_mos_ss(0, 0, i32::MIN, 8, 3, -8, 9).ret, 1);
        assert!(noted(&p, "FS-229"));
        let (mut p, _, e) = proc(mode);
        assert_eq!(p.mos_ss2_vol_ss(i32::MIN, 0, 8, 9, -1, 3, 11).ret, 1);
        assert!(noted(&p, "FS-229"));
        assert!(
            e.text()
                .starts_with("ERROR: MosSS2VolSS: the image (-1 x 3)")
        );
    }
}

#[test]
fn mosaic_sizes_and_bounds() {
    let (mut p, _, e) = proc(Fix);
    let m = p.vol_ss2_mos_ss(0, 0, 0, 3, 3, 8, 9);
    assert_eq!((m.ret, m.out), (1, None));
    assert_eq!(
        e.text(),
        "ERROR: VolSS2MosSS: number of columns in the mosaic (8) \nis not an integer multiple of the number of columns in \nthe image (3)\n"
    );
    let (mut p, _, e) = proc(Fix);
    assert_eq!(p.mos_ss2_vol_ss(0, 0, 8, 10, 4, 3, 1).ret, 1);
    assert!(
        e.text()
            .starts_with("ERROR: MosSS2Vol: number of row in the mosaic (10) \n")
    );
    // slice 11 of 8 x 3 x 11 in 32 x 9: inside the mosaic, outside the volume
    let (mut p, _, _) = proc(Fix);
    let m = p.vol_ss2_mos_ss(0, 0, 11, 8, 3, 32, 9);
    assert_eq!((m.out, m.oob), (Some([24, 6, 0]), 0));
    let v = p.mos_ss2_vol_ss(24, 6, 32, 9, 8, 3, 11);
    assert_eq!((v.out, v.oob), (Some([0, 0, 11]), 1));
    // a slice count of -2147483648 holds no slice (observed)
    assert_eq!(p.mos_ss2_vol_ss(21, 41, 21, 42, 7, 7, i32::MIN).oob, 1);
    assert!(!noted(&p, "FS-229"));
}

#[test]
fn check_mosaic_lines() {
    let (mut p, o, _) = proc(Fix);
    assert_eq!(p.check_mosaic(), 0);
    let t = o.text();
    let lines: Vec<&str> = t.lines().collect();
    assert_eq!(lines.len(), 8 * 3 * 11 + 3);
    assert_eq!(lines[0], "    0   0  0  0     0   0     0  0  0  0  1");
    assert_eq!(lines[264], "-----------------------------------");
    assert_eq!(lines[265], "  264   8  3 11    24   6     7  2 10  0  1");
    assert_eq!(lines[266], "  264   8  3 11    24   6     0  0 11  1  1");
}

#[test]
fn mat_file_write_layout() {
    let d = Dir::new("w");
    let (mut p, _, _) = proc(Fix);
    let f = d.name("o.mat");
    // rows 2, cols 3: element (row, col) is data[row * 3 + col], written column by column
    let data = [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0];
    assert_eq!(p.mat_file_write(&f, &data, 2, 3, b"ab"), 0);
    let b = d.read("o.mat");
    assert_eq!(
        (le(&b, 0), le(&b, 1), le(&b, 2), le(&b, 3), le(&b, 4)),
        (0, 2, 3, 0, 3)
    );
    assert_eq!(&b[20..23], b"ab\0");
    let vals: Vec<f64> = (0..6).map(|k| dbl(&b, 23 + 8 * k)).collect();
    assert_eq!(vals, [1.0, 4.0, 2.0, 5.0, 3.0, 6.0]);
    // a negative size writes the header alone
    assert_eq!(p.mat_file_write(&f, &[7.0], -1, -1, b""), 0);
    assert_eq!(d.read("o.mat").len(), 21);
    // a missing folder
    assert_eq!(
        p.mat_file_write(&d.name("missing/o.mat"), &data, 2, 3, b"x"),
        -1
    );
    assert_eq!(p.errno, 2);
}

#[test]
fn fs247_complex_matrix_written() {
    let d = Dir::new("247");
    let f = d.name("o.mat");
    let mut m = Matrix::zeros(1, 2, MATRIX_COMPLEX);
    m.set_pair(1, 1, 1.0, 2.0);
    m.set_pair(1, 2, 3.0, 4.0);
    let (mut p, _, _) = proc(Fix);
    assert_eq!(p.matlab_write(&m, &f, None), 0);
    assert!(noted(&p, "FS-247"));
    let b = d.read("o.mat");
    assert_eq!((le(&b, 1), le(&b, 2), le(&b, 3)), (1, 2, 1));
    assert_eq!(&b[20..27], b"matrix\0");
    let vals: Vec<f64> = (0..4).map(|k| dbl(&b, 27 + 8 * k)).collect();
    assert_eq!(vals, [1.0, 3.0, 2.0, 4.0]);
    let (mut p, _, _) = proc(Reproduce);
    assert_eq!(p.matlab_write(&m, &f, Some(b"z")), 0);
    assert!(noted(&p, "FS-247"));
    let b = d.read("o.mat");
    assert_eq!(le(&b, 3), 0);
    // its first rows * cols floats, the parts interleaved: (1, 2) as a real 1 x 2 matrix
    let vals: Vec<f64> = (0..2).map(|k| dbl(&b, 22 + 8 * k)).collect();
    assert_eq!(vals, [1.0, 2.0]);
    // a real matrix: no notice
    let r = Matrix::zeros(2, 2, MATRIX_REAL);
    let (mut p, _, _) = proc(Fix);
    assert_eq!(p.matlab_write(&r, &f, Some(b"r")), 0);
    assert!(!noted(&p, "FS-247"));
    assert_eq!(p.matlab_install_printf(), 0);
}
