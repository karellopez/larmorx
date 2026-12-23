// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! FreeSurfer's own DICOM loaders' golden cases (`mri_convert --no-dcm2niix`, and `-it siemens`):
//! made-up series of a few small images (`tests/shared/dicom.rs`), one per path of the loaders:
//! slices, frames, mosaics, diffusion weighting, scale factors, what is missing; Siemens', GE's,
//! Philips' and another maker's.
#![allow(dead_code)]

use std::path::Path;

#[path = "../shared/dicom.rs"]
mod dicom;
#[path = "../shared/golden.rs"]
pub mod golden;

use dicom::{Dicom, Syntax};
use golden::{Case, Golden, c};

/// The program's cases.
pub const GOLDEN: Golden = Golden {
    run: larmorx_freesurfer_volumes::mri_convert::main::run,
    env: &[("OMP_NUM_THREADS", "1"), ("USER", "golden")],
    // (the official program has its own colour table, which nothing here uses)
    port_env: &[("FREESURFER_HOME", "home")],
    volatile: &[],
    inputs: write_inputs,
    cases,
    fix_cases,
};

fn cases() -> Vec<Case> {
    let mut v = Vec::new();
    let out = "o.mgh o.mghdti.bvals o.mghdti.bvecs o.bvals o.voxel_space.bvecs o.scanner_space.bvecs fileinfo.txt first.txt";
    let mut one = |args: &str, env: &str| {
        v.push(c(&format!("{args} o.mgh"), out).env(env));
    };
    for name in [
        "slices/a00",
        "slices/a05",
        "frames/a00",
        "mosaic/a00",
        "mosaic/a02",
        "fovmosaic/a00",
        "turned/a00",
        "dwi/a00",
        "dwislices/a00",
        "rescale/a00",
        "scale/a00",
        "large/a00",
        "noascii/a00",
        "noasciimosaic/a00",
        "implicit/a00",
        "big/a00",
        "bare/a00",
        "short/a00",
        "extra/a00",
        "missing/a00",
        "bare2/a00",
        "old/a00",
        "align/a00",
        "twoseries/a00",
        "twoseries/b01",
        "same/a00",
        "version/a00",
        "version2/a00",
        "nodir/a00",
    ] {
        one(&format!("--no-dcm2niix {name}"), "");
    }
    for name in ["slices/a00", "mosaic/a01"] {
        for more in [
            "-it siemens",
            "--no-dcm2niix -it siemens_dicom",
            "--no-dcm2niix -nth 0",
            "--no-dcm2niix -ro",
            "--no-dcm2niix --auto-slice-res",
            "--no-dcm2niix --slice-res-thickness",
            "--no-dcm2niix --sdcmlist list.txt",
            "--no-dcm2niix --sdcmlist other.txt",
            "--no-dcm2niix --first-dicom first.txt",
            "--no-dcm2niix -dicomread0",
        ] {
            one(&format!("{more} {name}"), "");
        }
    }
    // the other makers' (`DICOMRead2`), and the oldest loader
    for name in [
        "ge/a00",
        "ge/a03",
        "geanat/a00",
        "gedwi/a00",
        "philips/a00",
        "philipsdwi/a00",
        "other/a00",
        "nomaker/a00",
        "gerescale/a00",
        "gesigned/a00",
        "gelarge/a00",
        "gebyte/a00",
        "gebits/a00",
        "gesame/a00",
        "geodd/a00",
        "gemissing/a00",
        "genothick/a00",
        "getwo/a00",
        "getwo/b01",
        "gerle/a00",
        "getie/a00",
        "geimplicit/a00",
    ] {
        one(&format!("--no-dcm2niix {name}"), "");
        // (without diffusion elements, or directions, FreeSurfer's oldest loader takes memory it
        // never set: `fix_cases`)
        let folder = name.split('/').next().unwrap_or("");
        if !["geanat", "other", "nomaker", "gemissing"].contains(&folder) {
            one(&format!("--no-dcm2niix -dicomread0 {name}"), "");
        }
    }
    for name in ["ge/a00", "philipsdwi/a00"] {
        for more in [
            "--no-dcm2niix -nth 1",
            "--no-dcm2niix -ro",
            "-it dicom --no-dcm2niix",
        ] {
            one(&format!("{more} {name}"), "");
        }
    }
    one("--no-dcm2niix -it dicom slices/a00", "");
    one("--no-dcm2niix -it dicom dwislices/a00", "");
    one("--no-dcm2niix -it dicom gone/a00", "");
    for (name, env) in [
        ("gerescale/a00", "FS_RESCALE_DICOM=0"),
        ("geodd/a00", "IGNORE_FRAME_COUNT_CHECK=1"),
        ("gemissing/a00", "FS_FIX_DICOMS=1"),
        ("gesame/a00", "FS_FIX_DICOMS=1"),
        ("ge/a00", "FS_LOAD_DWI=0"),
        ("geanat/a00", "FS_LOAD_DWI=0"),
        ("philips/a00", "FS_LOAD_DWI=1"),
        ("philipsdwi/a00", "FS_DESIRED_BVEC_SPACE=1"),
        ("gedwi/a00", "FS_dcmGetDWIParamsSiemens_VoxelSpace=1"),
        ("rescale/a00", "FS_RESCALE_DICOM=0"),
        ("rescale/a00", "FS_RESCALE_DICOM=1"),
        ("scale/a00", "FS_NO_SLICE_SCALE_FACTOR=1"),
        ("mosaic/a00", "FS_MOSAIC_FIX_NOASCII=1"),
        ("mosaic/a00", "SDCM_ISMOSAIC_OVERRIDE=0"),
        ("mosaic/a00", "NSLICES_OVERRIDE=2"),
        ("mosaic/a00", "NROWS_OVERRIDE=4 NCOLS_OVERRIDE=4"),
        ("mosaic/a00", "USE_SIEMENSASCIITAG=1"),
        ("frames/a00", "FS_SAME_SLICE_THRESH=5"),
        ("dwi/a00", "FS_LOAD_DWI=0"),
        ("dwi/a00", "FS_DESIRED_BVEC_SPACE=1"),
        ("dwi/a00", "FS_dcmGetDWIParamsSiemens_VoxelSpace=1"),
        ("dwislices/a00", "FS_dcmGetDWIParamsSiemens_VoxelSpace=1"),
        ("nasty/a00", "FS_ALLOW_DWI_SIEMENS_ALT=1"),
        ("nasty/a00", "FS_ALLOW_DWI_SIEMENS_ALT=0"),
        ("nasty/a00", ""),
    ] {
        one(&format!("--no-dcm2niix {name}"), env);
    }
    v
}

/// The cases FreeSurfer cannot be compared on: its reads outside the pixels (FS-2019), its crashes
/// (FS-2015 to FS-2017), compressed pixels (FS-2134: its messages name a temporary file).
fn fix_cases() -> Vec<Case> {
    [
        "--no-dcm2niix few/a00",
        "--no-dcm2niix -nth 1 mosaic/a00",
        "--no-dcm2niix -nth 9 mosaic/a00",
        "--no-dcm2niix nodirection/a00",
        "--no-dcm2niix eight/a00",
        "--no-dcm2niix jpeg/a00",
        "--no-dcm2niix gejpeg/a00",
        "--no-dcm2niix gefew/a00",
        "--no-dcm2niix -dicomread0 gefew/a00",
        "--no-dcm2niix gemany/a00",
        "--no-dcm2niix -dicomread0 geanat/a00",
        "--no-dcm2niix -dicomread0 other/a00",
        "--no-dcm2niix -dicomread0 nomaker/a00",
        "--no-dcm2niix -dicomread0 gemissing/a00",
    ]
    .iter()
    .map(|a| c(&format!("{a} o.mgh"), "o.mgh"))
    .collect()
}

/// Turns an image into one of GE's with this b-value (`-`: without the diffusion elements).
fn ge(d: &mut Dicom, b: &str) {
    d.text(8, 0x70, "LO", "GE MEDICAL SYSTEMS")
        .without(0x29, 0x1020);
    if b != "-" {
        d.text(0x43, 0x1039, "IS", &format!("{b}\\8\\0\\0"))
            .text(0x19, 0x10bb, "DS", "0.6")
            .text(0x19, 0x10bc, "DS", "-0.48")
            .text(0x19, 0x10bd, "DS", "0.64");
    }
}

fn philips(d: &mut Dicom, b: Option<f64>) {
    d.text(8, 0x70, "LO", "Philips Medical Systems")
        .without(0x29, 0x1020);
    if let Some(b) = b {
        d.set(0x18, 0x9087, "FD", b.to_le_bytes().to_vec());
        let v = [0.0f64, 0.6, -0.8];
        let v = v.iter().flat_map(|x| x.to_le_bytes()).collect();
        d.set(0x18, 0x9089, "FD", v);
    }
}

/// The series of the other makers.
#[allow(clippy::type_complexity)]
fn others(slices: &dyn Fn(&str, Syntax, i32, &dyn Fn(&mut Dicom, At))) {
    use Syntax::{Explicit, Implicit};
    let plain = |folder: &str, frames: i32, change: &dyn Fn(&mut Dicom, At)| {
        slices(folder, Explicit, frames, &|d, at| {
            ge(d, "0");
            change(d, at);
        });
    };
    let nothing = |_: &mut Dicom, _: At| {};
    plain("ge", 2, &nothing);
    slices("geimplicit", Implicit, 1, &|d, _| ge(d, "0"));
    slices("geanat", Explicit, 1, &|d, _| ge(d, "-"));
    slices("gedwi", Explicit, 2, &|d, at| {
        ge(d, if at.frame == 0 { "0" } else { "1000" });
    });
    slices("philips", Explicit, 1, &|d, _| philips(d, None));
    slices("philipsdwi", Explicit, 3, &|d, at| {
        philips(d, Some([0.0, 800.0, 400.0][at.frame as usize]));
    });
    slices("other", Explicit, 1, &|d, _| {
        d.text(8, 0x70, "LO", "TOSHIBA").without(0x29, 0x1020);
    });
    slices("nomaker", Explicit, 1, &|d, _| {
        d.without(8, 0x70).without(0x29, 0x1020);
    });
    plain("gerescale", 1, &|d, at| {
        let slope = if at.slice == 1 { "2" } else { "0.75" };
        d.text(0x28, 0x1052, "DS", "-5.5")
            .text(0x28, 0x1053, "DS", slope);
    });
    plain("gesigned", 1, &|d, at| {
        d.us(0x28, 0x103, 1);
        pixels(d, 8, 6, |c, r| c * 40 - r * 60 + at.slice);
    });
    plain("gelarge", 1, &|d, at| {
        pixels(d, 8, 6, |c, r| 32000 + c * 200 + r * 30 + at.slice);
    });
    plain("gebyte", 1, &|d, at| {
        d.us(0x28, 0x100, 8);
        let b = (0..48).map(|k| (k * 5 + at.slice) as u8).collect();
        d.set(0x7fe0, 0x10, "OB", b);
    });
    plain("gebits", 1, &|d, _| {
        d.us(0x28, 0x100, 32);
    });
    plain("gesame", 1, &|d, _| {
        d.text(0x20, 0x32, "DS", "-20\\-10\\12.5");
    });
    plain("geodd", 2, &|d, at| {
        // one slice's second image elsewhere
        if at.slice == 4 && at.frame == 1 {
            d.text(0x20, 0x32, "DS", "-20\\60\\12.5");
        }
        if at.slice == 0 && at.frame == 1 {
            d.text(0x20, 0x32, "DS", "-20\\70\\12.5");
        }
    });
    plain("gemissing", 1, &|d, _| {
        for (g, e) in [
            (0x20, 0x37),
            (0x28, 0x30),
            (0x18, 0x88),
            (0x18, 0x50),
            (0x20, 0x13),
            (0x18, 0x81),
            (0x18, 0x82),
            (0x18, 0x1312),
            (0x8, 0x20),
            (0x10, 0x10),
        ] {
            d.without(g, e);
        }
    });
    plain("genothick", 1, &|d, _| {
        d.without(0x18, 0x88).text(0x20, 0x11, "IS", "0");
    });
    plain("gerle", 1, &|d, _| {
        d.uid = Some("1.2.840.10008.1.2.5");
    });
    plain("gejpeg", 1, &|d, _| {
        d.uid = Some("1.2.840.10008.1.2.4.70");
    });
    plain("getie", 1, &|d, at| {
        if at.image == 4 {
            *d = image(
                Explicit,
                At {
                    image: 1,
                    slice: 0,
                    ..at
                },
            );
            ge(d, "0");
        }
    });
    plain("gefew", 1, &|d, at| {
        if at.slice == 2 {
            pixels(d, 8, 4, |c, r| c + r);
        }
    });
    plain("gemany", 1, &|d, _| {
        d.text(0x28, 0x8, "IS", "3");
        pixels(d, 8, 18, |c, r| c + r);
    });
}

/// The numbers of a series' image.
#[derive(Clone, Copy)]
struct At {
    series: i32,
    image: i32,
    slice: i32,
    frame: i32,
}

/// A Siemens image of 8 x 6 pixels, 2 x 2.5 mm, one of five oblique slices 3 mm apart.
fn image(syntax: Syntax, at: At) -> Dicom {
    let mut d = Dicom::new(syntax);
    // (columns along (0.8, 0.6, 0), rows along (0, 0, -1), slices along (-0.6, 0.8, 0) in LPS)
    let z = f64::from(at.slice) * 3.0;
    let place = [-20.0 - 0.6 * z, -10.0 + 0.8 * z, 12.5];
    d.text(8, 0x20, "DA", "20200102")
        .text(8, 0x30, "TM", "101112")
        .text(8, 0x31, "TM", "101113.25")
        .text(8, 0x32, "TM", "101114")
        .text(8, 0x70, "LO", "SIEMENS")
        .text(8, 0x1090, "LO", "Made")
        .text(0x10, 0x10, "PN", "Nobody")
        .text(0x18, 0x23, "CS", "2D")
        .text(0x18, 0x24, "SH", "*made2d1")
        .text(0x18, 0x50, "DS", "2.75")
        .text(0x18, 0x80, "DS", "2000")
        .text(0x18, 0x81, "DS", "30")
        .text(0x18, 0x82, "DS", "900")
        .text(0x18, 0x86, "IS", "1")
        .text(0x18, 0x87, "DS", "3")
        .text(0x18, 0x88, "DS", "3")
        .text(0x18, 0x1020, "LO", "syngo MR B17")
        .text(0x18, 0x1030, "LO", "made_up")
        .text(0x18, 0x1312, "CS", "COL")
        .text(0x18, 0x1314, "DS", "80")
        .text(0x20, 0x11, "IS", &at.series.to_string())
        .text(0x20, 0x13, "IS", &at.image.to_string())
        .text(
            0x20,
            0x32,
            "DS",
            &format!("{}\\{}\\{}", place[0], place[1], place[2]),
        )
        .text(0x20, 0x37, "DS", "0.8\\0.6\\0\\0\\0\\-1")
        .us(0x28, 0x10, 6)
        .us(0x28, 0x11, 8)
        .text(0x28, 0x30, "DS", "2\\2.5")
        .us(0x28, 0x100, 16)
        .us(0x28, 0x101, 12)
        .us(0x28, 0x102, 11)
        .us(0x28, 0x103, 0)
        .us(0x28, 0x107, 900);
    pixels(&mut d, 8, 6, |c, r| {
        (c * 17 + r * 31 + at.slice * 101 + at.frame * 7) % 900
    });
    protocol(&mut d, &[("lRepetitions", "0")]);
    d
}

fn pixels(d: &mut Dicom, cols: i32, rows: i32, value: impl Fn(i32, i32) -> i32) {
    let mut b = Vec::new();
    for r in 0..rows {
        for c in 0..cols {
            b.extend_from_slice(&(value(c, r) as u16).to_le_bytes());
        }
    }
    d.set(0x7fe0, 0x10, "OW", b);
}

/// The text protocol among other bytes in (0029,1020), its field of view the image's.
fn protocol(d: &mut Dicom, more: &[(&str, &str)]) {
    let mut lines = vec![
        ("sSliceArray.asSlice[0].dPhaseFOV", "15"),
        ("sSliceArray.asSlice[0].dReadoutFOV", "16"),
        ("sSliceArray.asSlice[0].sNormal.dSag", "-0.6"),
        ("sSliceArray.asSlice[0].sNormal.dCor", "0.8"),
        ("sSliceArray.asSlice[0].sPosition.dSag", "-13.5"),
        ("sSliceArray.asSlice[0].sPosition.dCor", "-5.25"),
        ("sSliceArray.asSlice[0].sPosition.dTra", "5"),
        ("sSliceArray.lSize", "5"),
    ];
    lines.extend_from_slice(more);
    let mut b = b"\0\x01noise\0\x02### ASCCONV BEGIN object=made ###\n".to_vec();
    for (name, value) in lines {
        if value.is_empty() {
            continue;
        }
        b.extend_from_slice(format!("{name}\t = \t{value}\n").as_bytes());
    }
    b.extend_from_slice(b"### ASCCONV END ###\n\0\0after = 1\n");
    d.set(0x29, 0x1020, "OB", b);
}

/// A mosaic of 5 slices of 8 x 6 pixels in 3 x 3 tiles.
fn mosaic(syntax: Syntax, frame: i32, counted: bool, more: &[(&str, &str)]) -> Dicom {
    let mut d = image(
        syntax,
        At {
            series: 7,
            image: frame + 1,
            slice: 0,
            frame,
        },
    );
    d.us(0x28, 0x10, 18).us(0x28, 0x11, 24);
    pixels(&mut d, 24, 18, |c, r| {
        let slice = r / 6 * 3 + c / 8;
        if slice < 5 {
            ((c % 8) * 17 + (r % 6) * 31 + slice * 101 + frame * 7) % 900
        } else {
            0
        }
    });
    if counted {
        d.us(0x19, 0x100a, 5);
    }
    let mut lines = vec![("lRepetitions", "2")];
    lines.extend_from_slice(more);
    protocol(&mut d, &lines);
    d
}

fn diffusion(d: &mut Dicom, b: &str, v: [f64; 3]) {
    d.text(0x19, 0x100c, "IS", b);
    if b != "0" {
        let bytes = v.iter().flat_map(|x| x.to_le_bytes()).collect();
        d.set(0x19, 0x100e, "FD", bytes);
    }
}

const DIRECTIONS: [(&str, [f64; 3]); 3] = [
    ("0", [0.0; 3]),
    ("1000", [0.6, 0.0, 0.8]),
    ("700", [-0.48, 0.64, 0.6]),
];

fn write_inputs(dir: &Path) {
    use Syntax::{BigEndian, Explicit, Implicit};
    let write = |folder: &str, name: &str, b: Vec<u8>| {
        let d = dir.join(folder);
        std::fs::create_dir_all(&d).expect("a folder");
        std::fs::write(d.join(name), b).expect("written");
    };
    // five slices of `frames` images each, changed by `change`
    let slices = |folder: &str, syntax, frames: i32, change: &dyn Fn(&mut Dicom, At)| {
        for k in 0..5 * frames {
            // (written in another order than the slices')
            let (slice, frame) = ((k * 2) % 5, k / 5);
            let at = At {
                series: 3,
                image: k + 1,
                slice,
                frame,
            };
            let mut d = image(syntax, at);
            change(&mut d, at);
            write(folder, &format!("a{k:02}"), d.bytes());
        }
    };
    let nothing = |_: &mut Dicom, _: At| {};
    slices("slices", Explicit, 1, &nothing);
    write("slices", "notes.txt", b"not an image\n".to_vec());
    slices("frames", Explicit, 2, &nothing);
    slices("implicit", Implicit, 1, &nothing);
    slices("big", BigEndian, 1, &nothing);
    slices("bare", Syntax::Bare, 1, &nothing);
    slices("rescale", Explicit, 1, &|d, at| {
        let slope = if at.slice == 2 { "0.5" } else { "1.25" };
        d.text(0x28, 0x1052, "DS", "-10")
            .text(0x28, 0x1053, "DS", slope);
    });
    slices("scale", Explicit, 1, &|d, at| {
        let s = format!("Scale Factor {}.5", at.slice + 1);
        d.text(0x20, 0x4000, "LT", &s);
    });
    slices("large", Explicit, 1, &|d, at| {
        if at.slice == 1 {
            d.us(0x28, 0x107, 40000);
            pixels(d, 8, 6, |c, r| 39000 + c * 11 + r);
        }
    });
    slices("noascii", Explicit, 1, &|d, _| {
        d.without(0x29, 0x1020);
    });
    slices("short", Explicit, 2, &nothing);
    std::fs::remove_file(dir.join("short/a07")).expect("removed");
    slices("missing", Explicit, 1, &|d, _| {
        for (g, e) in [
            (0x18, 0x81),
            (0x18, 0x82),
            (0x18, 0x1314),
            (0x18, 0x1312),
            (0x18, 0x1030),
            (0x8, 0x31),
            (0x28, 0x107),
        ] {
            d.without(g, e);
        }
    });
    slices("bare2", Explicit, 1, &|d, _| {
        // the thickness alone, no spacing; numbers the reader falls back on
        d.without(0x18, 0x88)
            .without(0x18, 0x80)
            .without(0x18, 0x86)
            .without(0x18, 0x87);
    });
    slices("nodir", Explicit, 1, &|d, _| {
        d.without(0x20, 0x37).without(0x28, 0x30);
    });
    slices("dwislices", Explicit, 3, &|d, at| {
        let (b, v) = DIRECTIONS[at.frame as usize];
        diffusion(d, b, v);
    });
    slices("nodirection", Explicit, 1, &|d, _| {
        d.text(0x19, 0x100c, "IS", "1000");
    });
    slices("nasty", Explicit, 2, &|d, at| {
        let mut s = b"\x01\x02Bad\0B_value\0\0\x03".to_vec();
        s.extend_from_slice(if at.frame == 0 { b"0.0 " } else { b"800.5 " });
        s.extend_from_slice(b"\0Dir\0DiffusionGradientDirection\0\x01 0.6\0 -0.8 \0 0.0 \0end");
        d.set(0x29, 0x1010, "OB", s);
    });
    slices("few", Explicit, 1, &|d, at| {
        if at.slice == 3 {
            pixels(d, 8, 4, |c, r| c + r);
        }
    });
    slices("eight", Explicit, 1, &|d, _| {
        d.us(0x28, 0x100, 8);
    });
    slices("jpeg", Explicit, 1, &|d, _| {
        d.uid = Some("1.2.840.10008.1.2.4.70");
    });
    slices("same", Explicit, 1, &|d, at| {
        // two images that nothing tells apart
        if at.image == 4 {
            *d = image(
                Explicit,
                At {
                    image: 1,
                    slice: 0,
                    ..at
                },
            );
        }
    });
    slices("twoseries", Explicit, 1, &nothing);
    for k in 0..5 {
        let at = At {
            series: 4,
            image: k + 1,
            slice: k,
            frame: 1,
        };
        write(
            "twoseries",
            &format!("b{k:02}"),
            image(Explicit, at).bytes(),
        );
    }

    // mosaics of three frames
    let mosaics = |folder: &str,
                   n: i32,
                   counted: bool,
                   more: &[(&str, &str)],
                   change: &dyn Fn(&mut Dicom, i32)| {
        for f in 0..n {
            let mut d = mosaic(Explicit, f, counted, more);
            change(&mut d, f);
            write(folder, &format!("a{f:02}"), d.bytes());
        }
    };
    let same = |_: &mut Dicom, _: i32| {};
    mosaics("mosaic", 3, true, &[], &same);
    mosaics("fovmosaic", 3, false, &[], &same);
    mosaics("extra", 4, true, &[], &same);
    mosaics(
        "turned",
        3,
        true,
        &[("sSliceArray.ucImageNumbCor", "0x1")],
        &same,
    );
    mosaics("noasciimosaic", 3, true, &[], &|d, _| {
        d.without(0x29, 0x1020);
    });
    mosaics("dwi", 3, true, &[], &|d, f| {
        let (b, v) = DIRECTIONS[f as usize];
        diffusion(d, b, v);
    });
    let mut a: Vec<(String, String)> = (0..16)
        .map(|k| {
            let v = if k % 5 == 0 { 1.0 } else { f64::from(k) / 64.0 };
            (format!("sAutoAlign.dAAMatrix[{k}]"), v.to_string())
        })
        .collect();
    a.remove(3);
    let a: Vec<(&str, &str)> = a.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
    mosaics("align", 2, true, &a, &same);
    let numaris = |v: &'static str| {
        move |d: &mut Dicom, _: i32| {
            d.text(0x18, 0x1020, "LO", v);
        }
    };
    mosaics("version", 3, true, &[], &numaris("syngo MR 2002B 4VA21A"));
    mosaics("version2", 3, true, &[], &numaris("3VA12B"));
    // an old diffusion sequence without lRepetitions
    for f in 0..3 {
        let mut d = mosaic(Explicit, f, true, &[]);
        d.text(0x18, 0x24, "SH", "ep_b1000#2");
        let lines = [
            ("sDiffusion.lDiffDirections", "2"),
            ("sWiPMemBlock.alFree[8]", "2"),
        ];
        protocol(&mut d, &lines);
        write("old", &format!("a{f:02}"), d.bytes());
    }
    others(&slices);
    // (two studies: two series and two times)
    for k in 0..4 {
        let at = At {
            series: 4 + k / 2,
            image: k % 2 + 1,
            slice: k % 2,
            frame: k,
        };
        let mut d = image(Explicit, at);
        ge(&mut d, "0");
        d.text(8, 0x31, "TM", if k < 2 { "101010" } else { "111111" });
        let name = format!("{}{:02}", if k < 2 { "a" } else { "b" }, k % 2);
        write("getwo", &name, d.bytes());
    }
    std::fs::write(dir.join("list.txt"), "x/a00 a01\na02\n").expect("written");
    std::fs::write(dir.join("other.txt"), " a02 \n").expect("written");
    std::fs::create_dir_all(dir.join("home")).expect("a folder");
    std::fs::write(
        dir.join("home").join("FreeSurferColorLUT.txt"),
        "0 Unknown 0 0 0 0\n1 First 10 20 30 0\n",
    )
    .expect("written");
}
