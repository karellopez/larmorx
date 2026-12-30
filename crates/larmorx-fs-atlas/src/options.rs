// SPDX-License-Identifier: Apache-2.0
//! The other stated options' methods (spec §4.11, the options recon-all does not use): `-RH`'s
//! mapping line, `-ri`'s label scales and offsets, `-write_gca`'s atlas and `-VF`'s vector field.
//! The atlas's removals (`-LH`, `-RH`, `-NOCEREBELLUM`) are in [`crate::model`], `-B`'s blur in
//! [`crate::image`], `-scale_smoothness`'s passes in [`crate::descent`].

use std::io::{BufReader, Write};

use larmorx_core::cscan::{is_c_space, strtof, strtol10};
use larmorx_core::defects::{FS_280, FS_1483};
use larmorx_fs_core::Process;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::strings::fgetl;

use crate::gca::Atlas;
use crate::mgh::Place;
use crate::model::NO_CLASS;
use crate::names::label_name;
use crate::renorm::Scales;

/// The largest label `-ri`'s tables hold.
pub const MAX_LABEL: usize = 5307;

fn f(fmt: &str, v: f64) -> String {
    String::from_utf8_lossy(&sprintf_f64(fmt.as_bytes(), v)).into_owned()
}

fn line(p: &mut Process, text: impl AsRef<[u8]>) {
    p.put_out(text.as_ref());
    p.put_out(b"\n");
}

/// C's `nint`: rounded half away from zero.
fn nint(v: f64) -> i64 {
    v.round() as i64
}

/// `-RH`'s line (spec §4.11): the point `(nint(0.4 W), -1, -1)` through the input-to-atlas
/// matrix as read (`m`), each coordinate rounded to the nearest integer.
pub fn rh_mapping_line(width: i32, m: &[[f64; 4]; 4]) -> String {
    let a = nint(0.4 * width as f64);
    let v = [a as f64, -1.0, -1.0];
    let q: Vec<i64> = (0..3)
        .map(|r| nint(m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2] + m[r][3]))
        .collect();
    format!(
        "mapping by transform ({a}, -1, -1) --> ({}, {}, {}) for rgb writing",
        q[0], q[1], q[2]
    )
}

/// One line of a `-ri` file read as `%d %s %f %f`: the label, scale and offset read (`None`
/// from the first field that does not read on).
fn scan_line(s: &[u8]) -> (Option<i32>, Option<f32>, Option<f32>) {
    let (v, used) = strtol10(s);
    if used == 0 {
        return (None, None, None);
    }
    let label = Some(v as i32);
    let mut i = used;
    while i < s.len() && is_c_space(s[i]) {
        i += 1;
    }
    let w = i;
    while i < s.len() && !is_c_space(s[i]) {
        i += 1;
    }
    if i == w {
        return (label, None, None);
    }
    let (sc, used) = strtof(&s[i..]);
    if used == 0 {
        return (label, None, None);
    }
    i += used;
    let (of, used) = strtof(&s[i..]);
    if used == 0 {
        return (label, Some(sc), None);
    }
    (label, Some(sc), Some(of))
}

/// A `-ri` error (FS-1483, rule B): its line on standard error and status 1.
fn ri_error(p: &mut Process, text: String) -> i32 {
    p.flush();
    p.put_err(format!("{text}\n").as_bytes());
    p.note(
        &FS_1483,
        "a -ri line whose label, scale and offset do not all read, or whose label is out of range, ends the program",
    );
    p.flush();
    1
}

/// `-ri`'s files (spec §4.11), read in order: per label the mean over the files of the scales
/// and offsets (single precision; a file without the label gives 1 and 0). The exit status when
/// a file does not open (255) or a line fails (FS-1483, 1).
pub fn read_intensities(p: &mut Process, files: &[Vec<u8>], place: &Place) -> Result<Scales, i32> {
    let nl = MAX_LABEL + 1;
    let mut ssum = vec![0.0f32; nl];
    let mut osum = vec![0.0f32; nl];
    for file in files {
        let name = String::from_utf8_lossy(file).into_owned();
        line(p, format!("reading label scales and offsets from {name}"));
        line(p, format!("reading intensity scales from {name}"));
        let fh = match std::fs::File::open(place.path(file)) {
            Ok(fh) => fh,
            Err(e) => {
                p.errno = e.raw_os_error().unwrap_or(2);
                let mut t = p.progname.clone();
                t.extend_from_slice(b": could not open intensity tracking file ");
                t.extend_from_slice(file);
                p.error_printf(codes::NO_FILE, &t);
                p.flush();
                return Err(255);
            }
        };
        let mut scale = vec![1.0f32; nl];
        let mut offset = vec![0.0f32; nl];
        let mut r = BufReader::new(fh);
        let mut n = 0;
        let mut prev: Option<(i32, f32, f32)> = None;
        while let Some(text) = fgetl(&mut r, 1024) {
            n += 1;
            let (l, s, o) = scan_line(&text);
            let full = l.is_some() && s.is_some() && o.is_some();
            let (l, s, o) = match (full, prev) {
                (true, _) => (l.unwrap_or(0), s.unwrap_or(1.0), o.unwrap_or(0.0)),
                // FS-1483 reproduced: the fields not read keep the previous line's values
                (false, Some((pl, ps, po))) if p.mode().reproduce() => {
                    p.note(
                        &FS_1483,
                        "a -ri line's fields that do not read keep the previous line's values",
                    );
                    (l.unwrap_or(pl), s.unwrap_or(ps), o.unwrap_or(po))
                }
                _ => {
                    let program = String::from_utf8_lossy(&p.progname).into_owned();
                    return Err(ri_error(
                        p,
                        format!(
                            "{program}: could not read a label, scale and offset from line {n} of {name}"
                        ),
                    ));
                }
            };
            if !(0..=MAX_LABEL as i32).contains(&l) {
                let program = String::from_utf8_lossy(&p.progname).into_owned();
                return Err(ri_error(
                    p,
                    format!("{program}: label {l} out of range in {name}"),
                ));
            }
            scale[l as usize] = s;
            offset[l as usize] = o;
            prev = Some((l, s, o));
            line(
                p,
                format!(
                    "label {} ({l}): {} + {}",
                    label_name(l),
                    f("%2.2f", s as f64),
                    f("%2.1f", o as f64)
                ),
            );
        }
        for l in 0..nl {
            ssum[l] += scale[l];
            osum[l] += offset[l];
        }
    }
    let k = files.len().max(1) as f32;
    Ok(Scales {
        scale: ssum.iter().map(|&v| (v / k) as f64).collect(),
        offset: osum.iter().map(|&v| (v / k) as f64).collect(),
        peak: vec![0.0; nl],
        computed: vec![true; nl],
    })
}

/// The atlas in `-write_gca`'s layout (spec §4.11 items 1 to 4), big-endian; with the labels beside
/// each class where the atlas was read with them (`mri_ca_label`).
pub fn gca_bytes(atlas: &Atlas) -> Vec<u8> {
    let mut b = Vec::with_capacity(64 << 20);
    let fl = |b: &mut Vec<u8>, v: f32| b.extend_from_slice(&v.to_be_bytes());
    let it = |b: &mut Vec<u8>, v: i32| b.extend_from_slice(&v.to_be_bytes());
    fl(&mut b, 5.0);
    fl(&mut b, atlas.prior_spacing);
    fl(&mut b, atlas.node_spacing);
    for d in atlas.prior_dims {
        it(&mut b, d as i32);
    }
    for d in atlas.node_dims {
        it(&mut b, d as i32);
    }
    it(&mut b, atlas.ninputs as i32);
    let beside = atlas.neighbours.as_ref();
    it(
        &mut b,
        if beside.is_some() {
            atlas.flags
        } else {
            atlas.flags | 1
        },
    );
    let n = atlas.ninputs;
    let ncov = atlas.ncov();
    for node in 0..atlas.nodes() {
        let (a, e) = (
            atlas.class_start[node] as usize,
            atlas.class_start[node + 1] as usize,
        );
        it(&mut b, (e - a) as i32);
        it(&mut b, atlas.node_total[node]);
        for c in a..e {
            it(&mut b, atlas.class_label[c] as i32);
            for &m in &atlas.class_mean[c * n..(c + 1) * n] {
                fl(&mut b, m);
            }
            for &v in &atlas.class_cov[c * ncov..(c + 1) * ncov] {
                fl(&mut b, v);
            }
            if let Some(nb) = beside {
                for side in nb.start[6 * c..=6 * c + 6].windows(2) {
                    let of = side[0] as usize..side[1] as usize;
                    it(&mut b, of.len() as i32);
                    for i in of {
                        it(&mut b, i32::from(nb.label[i]));
                        fl(&mut b, nb.prior[i]);
                    }
                }
            }
        }
    }
    for pp in 0..atlas.priors() {
        let (a, e) = (
            atlas.prior_start[pp] as usize,
            atlas.prior_start[pp + 1] as usize,
        );
        it(&mut b, (e - a) as i32);
        it(&mut b, atlas.prior_total[pp]);
        for i in a..e {
            it(&mut b, atlas.prior_label[i] as i32);
            fl(&mut b, atlas.prior_value[i]);
        }
    }
    it(&mut b, 0xab2c);
    it(&mut b, 2);
    it(&mut b, 1);
    it(&mut b, atlas.kind);
    if atlas.kind == 1 {
        it(&mut b, 1);
        it(&mut b, 3);
        for i in 0..n {
            let [tr, fa, te] = atlas.mr.get(i).copied().unwrap_or([0.0; 3]);
            fl(&mut b, tr);
            fl(&mut b, fa);
            fl(&mut b, te);
        }
    }
    if let Some((_, bytes)) = &atlas.table {
        it(&mut b, 4);
        b.extend_from_slice(bytes);
    }
    let g = &atlas.geometry;
    it(&mut b, 3);
    for axis in g.cosines {
        for v in axis {
            fl(&mut b, v);
        }
    }
    for v in g.centre {
        fl(&mut b, v);
    }
    it(&mut b, g.width);
    it(&mut b, g.height);
    it(&mut b, g.depth);
    for v in g.sizes {
        fl(&mut b, v);
    }
    b
}

/// `-write_gca <file>` (spec §4.11): `writing normalized gca to <file>...` and the atlas written
/// (compressed as a gzip stream when the name holds `.gcz`, as FreeSurfer's file is: relay 32); a
/// file that cannot be made prints its C-style error and the program goes on.
pub fn write_gca(p: &mut Process, atlas: &Atlas, name: &[u8], place: &Place) {
    let mut m = b"writing normalized gca to ".to_vec();
    m.extend_from_slice(name);
    m.extend_from_slice(b"...");
    line(p, m);
    write_atlas(p, atlas, name, place);
}

/// The atlas written, without a line about it ([`write_gca`]).
pub fn write_atlas(p: &mut Process, atlas: &Atlas, name: &[u8], place: &Place) {
    let bytes = gca_bytes(atlas);
    let zlib = name.windows(4).any(|w| w == b".gcz");
    let ok = std::fs::File::create(place.path(name)).is_ok_and(|fh| {
        let w = std::io::BufWriter::new(fh);
        if zlib {
            let mut z = flate2::write::GzEncoder::new(w, flate2::Compression::default());
            z.write_all(&bytes)
                .and_then(|_| z.finish())
                .and_then(|mut w| w.flush())
                .is_ok()
        } else {
            let mut w = w;
            w.write_all(&bytes).and_then(|_| w.flush()).is_ok()
        }
    });
    if !ok {
        let mut t = b"GCAwrite(".to_vec();
        t.extend_from_slice(name);
        t.extend_from_slice(b"): could not open file");
        p.errno = 0;
        p.error_printf(codes::BAD_PARM, &t);
    }
}

/// `-VF <file>` (spec §4.11): one line per node (x outermost, then y, then z) `%f %f %f %f`, the
/// node's position minus its original position and its class's first-frame mean (0 without a
/// class). `Err(255)` when the file cannot be made (FS-280, rule B: its message printed).
pub fn write_vector_field(
    p: &mut Process,
    (name, place): (&[u8], &Place),
    pos: &[[f64; 3]],
    orig: &[[f64; 3]],
    class: &[u32],
    atlas: &Atlas,
) -> Result<(), i32> {
    let n = atlas.ninputs;
    let mut text = Vec::with_capacity(pos.len() * 40);
    for i in 0..pos.len() {
        let mean = if class[i] == NO_CLASS {
            0.0
        } else {
            atlas.class_mean[class[i] as usize * n] as f64
        };
        for v in [
            pos[i][0] - orig[i][0],
            pos[i][1] - orig[i][1],
            pos[i][2] - orig[i][2],
        ] {
            text.extend_from_slice(&sprintf_f64(b"%f", v));
            text.push(b' ');
        }
        text.extend_from_slice(&sprintf_f64(b"%f", mean));
        text.push(b'\n');
    }
    if std::fs::write(place.path(name), &text).is_err() {
        let mut t = b"mri_ca_register: could not open vector field file ".to_vec();
        t.extend_from_slice(name);
        t.extend_from_slice(b" for writing");
        p.note(
            &FS_280,
            "-VF's file that cannot be made ends the program (FreeSurfer writes through no stream)",
        );
        p.errno = 0;
        p.error_printf(codes::NO_FILE, &t);
        p.flush();
        return Err(255);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mgh::Geometry;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_fs_core::Environment;

    /// A 2 x 1 x 1 node grid over a 4 x 2 x 2 prior grid (spacings 2 and 4), one input.
    pub(crate) fn tiny_atlas() -> Atlas {
        Atlas {
            version: 5.0,
            prior_spacing: 2.0,
            node_spacing: 4.0,
            node_dims: [2, 1, 1],
            prior_dims: [4, 2, 2],
            ninputs: 1,
            flags: 0,
            geometry: Geometry {
                width: 8,
                height: 4,
                depth: 4,
                sizes: [1.0; 3],
                cosines: [[-1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]],
                centre: [0.5, -1.0, 2.0],
            },
            kind: 0,
            mr: vec![[0.0; 3]],
            class_start: vec![0, 3, 5],
            class_label: vec![0, 2, 41, 3, 42],
            class_mean: vec![5.0, 110.0, 108.0, 60.0, 61.0],
            class_cov: vec![25.0; 5],
            class_ntrain: vec![1, 2, 3, 4, 5],
            node_total: vec![10, 20],
            prior_start: (0..=16).map(|i| i * 2).collect(),
            prior_label: (0..16)
                .flat_map(|p| if p < 8 { [2u16, 41] } else { [42, 3] })
                .collect(),
            prior_value: (0..16)
                .flat_map(|p| {
                    if p % 2 == 0 {
                        [0.7f32, 0.3]
                    } else {
                        [0.4, 0.4]
                    }
                })
                .collect(),
            prior_total: vec![30; 16],
            neighbours: None,
            table: None,
            said: Vec::new(),
        }
    }

    /// A test's folder, gone with it whether it passes or not.
    struct Folder(std::path::PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let own = format!("larmorx-fs-atlas-options-{name}-{}", std::process::id());
            let d = std::env::temp_dir().join(own);
            std::fs::create_dir_all(&d).unwrap();
            Folder(d)
        }

        fn join(&self, name: &str) -> std::path::PathBuf {
            self.0.join(name)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn gca_written_reads_back() {
        let folder = Folder::new("written");
        let mut a = tiny_atlas();
        crate::model::remove_hemisphere(&mut a, &crate::model::LEFT_LABELS, 0x20);
        for name in ["w.gca", "w.gcz"] {
            let path = folder.join(name);
            let mut p = Process::silent(Environment::new(), UpstreamDefects::Fix);
            write_gca(
                &mut p,
                &a,
                path.to_string_lossy().as_bytes(),
                &Place::default(),
            );
            let b = Atlas::read(path.to_string_lossy().as_bytes(), &Place::default())
                .unwrap_or_else(|e| {
                    panic!("{}", String::from_utf8_lossy(&e.message));
                });
            assert_eq!(b.flags, 0x21);
            assert_eq!((b.node_dims, b.prior_dims), (a.node_dims, a.prior_dims));
            assert_eq!(
                (&b.class_start, &b.class_label, &b.class_mean, &b.class_cov),
                (&a.class_start, &a.class_label, &a.class_mean, &a.class_cov)
            );
            assert_eq!(
                (&b.prior_start, &b.prior_label, &b.prior_value),
                (&a.prior_start, &a.prior_label, &a.prior_value)
            );
            assert_eq!(
                (&b.node_total, &b.prior_total),
                (&a.node_total, &a.prior_total)
            );
            assert_eq!(b.geometry, a.geometry);
        }
        // a file that cannot be made: the C-style error, the program goes on
        let mut p = Process::silent(Environment::new(), UpstreamDefects::Fix);
        write_gca(&mut p, &a, b"/nonexistent-folder/x.gca", &Place::default());
    }

    #[test]
    fn hemisphere_removed() {
        let mut a = tiny_atlas();
        crate::model::remove_hemisphere(&mut a, &crate::model::LEFT_LABELS, 0x20);
        // node 0's prior points (x 0, 1) have 2 as their most likely label (0.7) or tie 0.4/0.4
        // (the first, 2): node 0 reduced to its first class, label 0, mean 0
        assert_eq!(a.class_start, vec![0, 1, 3]);
        assert_eq!(a.class_label, vec![0, 0, 42]);
        assert_eq!(a.class_mean, vec![0.0, 0.0, 61.0]);
        assert_eq!(a.class_ntrain, vec![1, 4, 5]);
        // prior points 0..8 reduced to one entry of label 0 (prior kept); 8..16: 42 most likely
        // (0.7) or the first of a tie (42): label 3 becomes 0
        assert_eq!(&a.prior_start[..10], &[0, 1, 2, 3, 4, 5, 6, 7, 8, 10]);
        assert_eq!(&a.prior_label[..9], &[0, 0, 0, 0, 0, 0, 0, 0, 42]);
        assert_eq!(&a.prior_value[..2], &[0.7, 0.4]);
        assert_eq!(a.flags, 0x20);
        let mut c = tiny_atlas();
        crate::model::remove_cerebellum(&mut c);
        assert_eq!(c.class_label, tiny_atlas().class_label);
    }

    #[test]
    fn intensities_read() {
        let folder = Folder::new("intensities");
        let f1 = folder.join("ri1.txt");
        let f2 = folder.join("ri2.txt");
        std::fs::write(
            &f1,
            "# scales\n2 WM 1.10 2.0 110\n\n17 Hippocampus 0.90 -1.0 70\n",
        )
        .unwrap();
        std::fs::write(&f2, "2 WM 0.90 0.0\n").unwrap();
        let names = [f1.clone(), f2.clone()].map(|f| f.to_string_lossy().as_bytes().to_vec());
        let mut p = Process::silent(Environment::new(), UpstreamDefects::Fix);
        let sc = read_intensities(&mut p, &names, &Place::default()).unwrap();
        assert_eq!(sc.scale[2], ((1.10f32 + 0.90f32) / 2.0) as f64);
        assert_eq!(sc.offset[2], 1.0);
        assert_eq!(sc.scale[17], ((0.90f32 + 1.0f32) / 2.0) as f64);
        assert_eq!(sc.offset[17], -0.5);
        assert_eq!((sc.scale[3], sc.offset[3]), (1.0, 0.0));
        // a line that does not read: an error in fix; the previous line's values in reproduce
        std::fs::write(&f2, "2 WM 0.90 0.0\n17 Hippocampus\n").unwrap();
        let one = [names[1].clone()];
        let mut p = Process::silent(Environment::new(), UpstreamDefects::Fix);
        assert_eq!(
            read_intensities(&mut p, &one, &Place::default()).err(),
            Some(1)
        );
        let mut p = Process::silent(Environment::new(), UpstreamDefects::Reproduce);
        let sc = read_intensities(&mut p, &one, &Place::default()).unwrap();
        assert_eq!((sc.scale[17] as f32, sc.offset[17]), (0.90, 0.0));
        std::fs::write(&f2, "6000 X 1.0 0.0\n").unwrap();
        let mut p = Process::silent(Environment::new(), UpstreamDefects::Reproduce);
        assert_eq!(
            read_intensities(&mut p, &one, &Place::default()).err(),
            Some(1)
        );
        let mut p = Process::silent(Environment::new(), UpstreamDefects::Fix);
        assert_eq!(
            read_intensities(
                &mut p,
                &[b"/nonexistent-folder/ri.txt".to_vec()],
                &Place::default()
            )
            .err(),
            Some(255)
        );
    }

    #[test]
    fn rh_line_and_vector_field() {
        let folder = Folder::new("field");
        let mut id = [[0.0f64; 4]; 4];
        for (i, r) in id.iter_mut().enumerate() {
            r[i] = 1.0;
        }
        id[0][3] = 0.6;
        assert_eq!(
            rh_mapping_line(256, &id),
            "mapping by transform (102, -1, -1) --> (103, -1, -1) for rgb writing"
        );
        let a = tiny_atlas();
        let path = folder.join("vf.txt");
        let mut p = Process::silent(Environment::new(), UpstreamDefects::Fix);
        write_vector_field(
            &mut p,
            (path.to_string_lossy().as_bytes(), &Place::default()),
            &[[1.5, 2.0, -0.25], [0.0; 3]],
            &[[1.0, 2.0, 0.0], [0.0; 3]],
            &[1, NO_CLASS],
            &a,
        )
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "0.500000 0.000000 -0.250000 110.000000\n0.000000 0.000000 0.000000 0.000000\n"
        );
        let mut p = Process::silent(Environment::new(), UpstreamDefects::Fix);
        assert_eq!(
            write_vector_field(
                &mut p,
                (b"/nonexistent-folder/vf.txt", &Place::default()),
                &[],
                &[],
                &[],
                &a
            )
            .err(),
            Some(255)
        );
    }

    #[test]
    fn blur_in_type_rounds_each_pass() {
        let dims = [5, 1, 1];
        let mut v = vec![0.0f32, 0.0, 100.0, 0.0, 0.0];
        crate::image::blur_in_type(&mut v, dims, 1, 1.0, crate::mgh::kind::UCHAR);
        assert!(v.iter().all(|x| x.fract() == 0.0) && v[2] < 100.0 && v[1] > 0.0);
        let mut w = vec![0.0f32, 0.0, 100.0, 0.0, 0.0];
        crate::image::blur_in_type(&mut w, dims, 1, -1.0, crate::mgh::kind::UCHAR);
        crate::image::blur_in_type(&mut w, dims, 1, 1e-9, crate::mgh::kind::UCHAR);
        assert_eq!(w, vec![0.0, 0.0, 100.0, 0.0, 0.0]);
    }
}
