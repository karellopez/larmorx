// SPDX-License-Identifier: Apache-2.0
//! DICOM files made from nothing, the same ones everywhere: every maker, explicit and implicit
//! little endian, explicit big endian and bare data sets, with elements of the reader's own list
//! (`src/tags.rs`), sequences, frames, Siemens headers and moved private blocks. Seeded whole
//! numbers only. `validation/investigations/dcm2niix/made_up.py` makes larger sets of the same kind.

/// SplitMix64.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 33) % n as u64) as usize
    }

    /// Whether something with `n` chances in 100 happens.
    pub fn chance(&mut self, n: usize) -> bool {
        self.below(100) < n
    }

    pub fn pick<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())]
    }
}

pub const MAKERS: [&str; 14] = [
    "SIEMENS",
    "GE MEDICAL SYSTEMS",
    "Philips Medical Systems",
    "Philips",
    "TOSHIBA",
    "UIH",
    "Bruker BioSpin",
    "Hitachi",
    "Canon Medical",
    "Mediso",
    "MR Solutions",
    "Hyperfine",
    "CPS",
    "",
];

const WORDS: &str = "ORIGINAL\\PRIMARY\\M\\ND\\MOSAIC|DERIVED\\PRIMARY\\DIFFUSION\\ADC\\X|\
ORIGINAL\\PRIMARY\\P\\ND|ORIGINAL\\PRIMARY\\PHASE MAP\\FFE|ORIGINAL\\PRIMARY\\B0\\MAP|YES|NO|NONE|RF|\
GRADIENT|RF_AND_GRADIENT|INV|DIRECTIONAL|ISOTROPIC|MR|CT|PT|REAL|PHASE|MAGNITUDE|IMAGINARY|ROW|COL|\
M|F|3D|2D|EP\\SE|IR|epi|epi2|epiRT|epi_pepolar|b0map|EPI|EPI2|p2s4|p2|s3|F:2S|\
X_4_1_1_1_1_160_1_1_1_1_1_277|29_1_1_1_1_1_7_1|H12|PFF|MEDCOM_RESAMPLED|PALETTE_COLOR|QUADRUPED|\
DICOMANON 1|XA10A|XA60|LABEL|CONTROL|PSEUDOCONTINUOUS|PULSED|3D pulsed continuous|CS_SENSE_AI|\
0.75\\High|SAGITTAL|CORONAL|OFF_RESONANCE|ON_RESONANCE|LINEAR|REVERSE_LINEAR|SLICE_SELECT|\
fldyn3d1|fl2d1|AAHScout|gre_fsp|b1map|b=1000(0.5,-0.5,0.7)|Premier|SIGNA UHP|MR750|GEIIS|20201231|\
19000101|101500.250|20201231101500.25|0.5\\0.25\\7|960.5\\400\\17.9108\\0\\-9999|\
1\\0\\0\\0\\1\\0|-100.5\\-120\\30.25|-10.5 \\-20 \\30.25 |0.5 \\0.75|1\\\\2|[nii] a series (1) name|1000000750\\8\\0\\0|0|1|2|3|16|256|-5|1.5|\
2000|0.72|1e3| 12 |12abc|a long description of more than sixty-four characters, cut_at_the_end_of_";

/// The values that mean something to the element `t`.
fn fitting(t: u32) -> Vec<&'static str> {
    let name = format!("{:04x},{:04x} ", t & 0xffff, t >> 16);
    let lines = include_str!("words.txt").lines();
    let values = lines.filter_map(|line| line.strip_prefix(&name));
    values.flat_map(|v| v.split('|')).collect()
}

/// One byte order and form.
pub struct Writer {
    pub big: bool,
    pub explicit: bool,
}

const LONG: [&[u8; 2]; 4] = [b"OB", b"OW", b"UN", b"SQ"];

impl Writer {
    fn u16(&self, v: u16) -> [u8; 2] {
        if self.big {
            v.to_be_bytes()
        } else {
            v.to_le_bytes()
        }
    }

    fn u32(&self, v: u32) -> [u8; 4] {
        if self.big {
            v.to_be_bytes()
        } else {
            v.to_le_bytes()
        }
    }

    fn head(&self, tag: u32, vr: &[u8; 2], len: u32) -> Vec<u8> {
        let mut b = [self.u16(tag as u16), self.u16((tag >> 16) as u16)].concat();
        if !self.explicit || tag & 0xffff == 0xfffe {
            b.extend(self.u32(len));
        } else if LONG.contains(&vr) {
            b.extend(vr);
            b.extend([0, 0]);
            b.extend(self.u32(len));
        } else {
            b.extend(vr);
            b.extend(self.u16(len as u16));
        }
        b
    }

    pub fn element(&self, tag: u32, vr: &[u8; 2], value: &[u8]) -> Vec<u8> {
        let mut value = value.to_vec();
        if value.len() % 2 == 1 {
            value.push(if vr == b"UI" { 0 } else { b' ' });
        }
        let mut b = self.head(tag, vr, value.len() as u32);
        b.extend(value);
        b
    }

    pub fn sequence(&self, r: &mut Rng, tag: u32, items: &[Vec<u8>]) -> Vec<u8> {
        const UNTOLD: u32 = 0xffff_ffff;
        let mut body = Vec::new();
        for item in items {
            let told = r.chance(50);
            body.extend(self.head(
                0xe000_fffe,
                b"  ",
                if told { item.len() as u32 } else { UNTOLD },
            ));
            body.extend(item);
            if !told {
                body.extend(self.head(0xe00d_fffe, b"  ", 0));
            }
        }
        let told = r.chance(50);
        let mut b = self.head(tag, b"SQ", if told { body.len() as u32 } else { UNTOLD });
        b.extend(body);
        if !told {
            b.extend(self.head(0xe0dd_fffe, b"  ", 0));
        }
        b
    }

    fn doubles(&self, v: &[f64]) -> Vec<u8> {
        let bytes = |x: &f64| {
            if self.big {
                x.to_be_bytes()
            } else {
                x.to_le_bytes()
            }
        };
        v.iter().flat_map(bytes).collect()
    }

    fn floats(&self, v: &[f32]) -> Vec<u8> {
        let bytes = |x: &f32| {
            if self.big {
                x.to_be_bytes()
            } else {
                x.to_le_bytes()
            }
        };
        v.iter().flat_map(bytes).collect()
    }

    fn longs(&self, v: &[u32]) -> Vec<u8> {
        v.iter().flat_map(|&x| self.u32(x)).collect()
    }

    pub fn shorts(&self, v: &[u16]) -> Vec<u8> {
        v.iter().flat_map(|&x| self.u16(x)).collect()
    }

    fn value(&self, r: &mut Rng) -> (&'static [u8; 2], Vec<u8>) {
        const NUMBERS: [f64; 7] = [0.0, 1.0, -0.5, 0.75, 1000.0, 37.25, 2.0];
        let n = r.pick(&[1, 1, 1, 2, 3, 4]);
        match r.below(12) {
            0 => (r.pick(&[b"DS", b"US", b"CS"]), Vec::new()),
            1..=5 => {
                let words: Vec<&str> = WORDS.split('|').collect();
                (
                    r.pick(&[b"CS", b"LO", b"DS", b"SH"]),
                    r.pick(&words).as_bytes().to_vec(),
                )
            }
            6 | 7 => {
                let text: Vec<String> = (0..n)
                    .map(|_| format!("{}.{}", r.below(300) as i32 - 60, r.below(90)))
                    .collect();
                (b"DS", text.join("\\").into_bytes())
            }
            8 | 9 => {
                let v: Vec<u16> = (0..n)
                    .map(|_| r.pick(&[0, 1, 2, 3, 16, 300, 65000]))
                    .collect();
                (r.pick(&[b"US", b"SS"]), self.shorts(&v))
            }
            10 => {
                let v: Vec<f64> = (0..n).map(|_| r.pick(&NUMBERS)).collect();
                (b"FD", self.doubles(&v))
            }
            _ => {
                let v: Vec<f32> = (0..n).map(|_| r.pick(&NUMBERS) as f32).collect();
                (b"FL", self.floats(&v))
            }
        }
    }
}

/// A Siemens image header with whole items.
fn siemens_header(r: &mut Rng) -> Vec<u8> {
    const TAGS: [(&str, usize); 9] = [
        ("ICE_Dims", 1),
        ("NumberOfImagesInMosaic", 6),
        ("B_value", 6),
        ("DiffusionGradientDirection", 6),
        ("SliceNormalVector", 6),
        ("ImaRelTablePosition", 6),
        ("MosaicRefAcqTimes", 12),
        ("ProtocolSliceNumber", 6),
        ("PhaseEncodingDirectionPositive", 6),
    ];
    let chosen: Vec<(&str, usize)> = TAGS.into_iter().filter(|_| r.chance(70)).collect();
    let mut b = b"SV10\x04\x03\x02\x01".to_vec();
    b.extend((chosen.len().max(1) as u32).to_le_bytes());
    b.extend(77u32.to_le_bytes());
    let order = r.below(4);
    for (name, items) in chosen {
        let mut fixed = name.as_bytes().to_vec();
        fixed.resize(64, 0);
        b.extend(fixed);
        for v in [items as u32, 0x4446, 4, items as u32, 77] {
            b.extend(v.to_le_bytes());
        }
        for i in 0..items {
            let text = match name {
                "ICE_Dims" => r.pick(&["X_1_1_1", "29_1_1_7"]).to_owned(),
                "MosaicRefAcqTimes" => {
                    let place = [i, 11 - i, (i * 7) % 12, (i % 6) * 2][order];
                    format!("{}.5", place * 80)
                }
                _ => format!("{}.{:03}", r.below(3) as i32 - 1, r.below(1000)),
            };
            let mut text = text.into_bytes();
            text.push(0);
            for v in [text.len() as u32, text.len() as u32, 77, text.len() as u32] {
                b.extend(v.to_le_bytes());
            }
            text.resize(text.len().div_ceil(4) * 4, 0);
            b.extend(text);
        }
    }
    b
}

/// The frames of a multi-frame file: their groups and their number.
fn frames(w: &Writer, r: &mut Rng) -> (Vec<u8>, usize) {
    let (slices, volumes) = (1 + r.below(5), 1 + r.below(4));
    let mut order: Vec<(usize, usize)> = (0..volumes)
        .flat_map(|v| (0..slices).map(move |s| (s, v)))
        .collect();
    if r.chance(50) {
        for i in (1..order.len()).rev() {
            order.swap(i, r.below(i + 1));
        }
    }
    let (swapped, philips) = (r.chance(40), r.chance(50));
    let mut items = Vec::new();
    for (s, v) in order {
        let (s32, v32) = (s as u32 + 1, v as u32 + 1);
        let index = if swapped { [v32, s32] } else { [s32, v32] };
        let at = format!("-100.5\\-90.25\\{}.5", 3 * s);
        let place = w.element(tag(0x20, 0x32), b"DS", at.as_bytes());
        let mut item = w.sequence(r, tag(0x20, 0x9113), &[place]);
        let mut inner = w.element(tag(0x20, 0x9057), b"UL", &w.longs(&[s32]));
        inner.extend(w.element(tag(0x20, 0x9128), b"UL", &w.longs(&[v32])));
        inner.extend(w.element(tag(0x20, 0x9157), b"UL", &w.longs(&index)));
        item.extend(w.sequence(r, tag(0x20, 0x9111), &[inner]));
        let b = [0.0, 1000.0][usize::from(v > 0)];
        let mut dwi = w.element(tag(0x18, 0x9087), b"FD", &w.doubles(&[b]));
        dwi.extend(w.element(tag(0x18, 0x9075), b"CS", b"DIRECTIONAL"));
        let g = [
            [0.0, 0.0, 1.0],
            [0.6, 0.0, -0.8],
            [-0.8, 0.6, 0.0],
            [0.0; 3],
        ][v % 4];
        dwi.extend(w.element(tag(0x18, 0x9089), b"FD", &w.doubles(&g)));
        item.extend(w.sequence(r, tag(0x18, 0x9117), &[dwi]));
        if philips {
            let mut own = w.element(tag(0x18, 0x81), b"DS", [b"10", b"25"][v % 2]);
            own.extend(w.element(tag(0x2001, 0x100a), b"IS", s32.to_string().as_bytes()));
            own.extend(w.element(tag(0x2005, 0x10a0), b"FL", &w.floats(&[2.5 * v as f32])));
            item.extend(w.sequence(r, tag(0x2005, 0x140f), &[own]));
        }
        items.push(item);
    }
    (w.sequence(r, tag(0x5200, 0x9230), &items), items.len())
}

pub const fn tag(group: u32, element: u32) -> u32 {
    group | (element << 16)
}

/// The elements of `src/tags.rs` a file may hold before its voxels.
pub fn known() -> Vec<u32> {
    let number = |s: &str| u32::from_str_radix(s.trim().trim_start_matches("0x"), 16).unwrap();
    let list = include_str!("../../src/tags.rs")
        .lines()
        .filter_map(|line| {
            let (group, element) = line
                .split_once("u32 = tag(")?
                .1
                .split_once(')')?
                .0
                .split_once(',')?;
            Some(tag(number(group), number(element)))
        });
    let closed = [0x0001, 0x0002, 0xfffe, 0x7fe0, 0x5600, 0x5400];
    list.filter(|t| !closed.contains(&(t & 0xffff))).collect()
}

/// The bytes of file `i`.
pub fn file(i: usize, known: &[u32]) -> Vec<u8> {
    let r = &mut Rng(i as u64 * 7919 + 17);
    let form = i % 8;
    let w = Writer {
        big: form == 2,
        explicit: form != 1 && form != 4,
    };
    let bare = form == 4 || form == 5;
    let maker = MAKERS[i / 8 % MAKERS.len()];
    let sides = [4u16, 6, 12];
    let mut elements = vec![
        (
            tag(0x08, 0x70),
            w.element(tag(0x08, 0x70), b"LO", maker.as_bytes()),
        ),
        (
            tag(0x08, 0x08),
            w.element(tag(0x08, 0x08), b"CS", b"ORIGINAL\\PRIMARY\\M\\ND"),
        ),
        (
            tag(0x28, 0x10),
            w.element(tag(0x28, 0x10), b"US", &w.shorts(&[r.pick(&sides)])),
        ),
        (
            tag(0x28, 0x11),
            w.element(tag(0x28, 0x11), b"US", &w.shorts(&[r.pick(&sides)])),
        ),
        (
            tag(0x28, 0x30),
            w.element(tag(0x28, 0x30), b"DS", b"2.5\\2.25"),
        ),
        (
            tag(0x20, 0x32),
            w.element(tag(0x20, 0x32), b"DS", b"-10\\-20.5\\30"),
        ),
        (
            tag(0x20, 0x37),
            w.element(tag(0x20, 0x37), b"DS", b"1\\0\\0\\0\\1\\0"),
        ),
    ];
    for _ in 0..3 + r.below(40) {
        let t = r.pick(known);
        let own = matches!(t & 0xffff, 0x28 | 0x20) && r.chance(50);
        let (vr, value) = if t == tag(0x29, 0x1010) || r.chance(2) {
            elements.push((
                tag(0x29, 0x1010),
                w.element(tag(0x29, 0x1010), b"OB", &siemens_header(r)),
            ));
            continue;
        } else if let words = fitting(t)
            && !words.is_empty()
            && r.chance(70)
        {
            (
                r.pick(&[b"CS", b"LO", b"DS"]),
                r.pick(&words).as_bytes().to_vec(),
            )
        } else if own {
            (b"US", w.shorts(&[r.below(17) as u16]))
        } else {
            w.value(r)
        };
        let one = w.element(t, vr, &value);
        let nested = r.chance(5);
        elements.push((
            t,
            if nested {
                w.sequence(r, t, &[one])
            } else {
                one
            },
        ));
    }
    if r.chance(30) {
        let (groups, n) = frames(&w, r);
        elements.push((tag(0x5200, 0x9230), groups));
        elements.push((
            tag(0x28, 0x08),
            w.element(tag(0x28, 0x08), b"IS", n.to_string().as_bytes()),
        ));
    }
    let creators = [
        (0x19, "GEMS_ACQU_01"),
        (0x21, "SIEMENS MR SDI 02"),
        (0x43, "GEMS_PARM_01"),
        (0x51, "SIEMENS MR HEADER"),
        (0x65, "Image Private Header"),
        (0x2001, "Philips Imaging DD 001"),
        (0x2005, "Philips MR Imaging DD 001"),
    ];
    for (group, name) in creators {
        if r.chance(12) {
            let block = r.pick(&[0x10, 0x12, 0x20]);
            elements.push((
                tag(group, block),
                w.element(tag(group, block), b"LO", name.as_bytes()),
            ));
            for &t in known.iter().filter(|&&t| t & 0xffff == group) {
                if r.chance(30) {
                    let (vr, value) = w.value(r);
                    let moved = tag(group, (block << 8) | (t >> 16 & 0xff));
                    elements.push((moved, w.element(moved, vr, &value)));
                }
            }
        }
    }
    elements.sort_by_key(|(t, _)| (t & 0xffff, t >> 16));
    let mut body: Vec<u8> = elements.into_iter().flat_map(|(_, e)| e).collect();
    let voxels: Vec<u8> = (0..64).map(|_| r.next() as u8).collect();
    body.extend(w.element(tag(0x7fe0, 0x10), b"OW", &voxels));
    if bare {
        body.resize(body.len().max(256), 0);
        return body;
    }
    let syntax = match form {
        1 => "1.2.840.10008.1.2",
        2 => "1.2.840.10008.1.2.2",
        6 if r.chance(60) => r.pick(&[
            "1.2.840.10008.1.2.4.50",
            "1.2.840.10008.1.2.4.70",
            "1.2.840.10008.1.2.4.80",
            "1.2.840.10008.1.2.4.90",
            "1.2.840.10008.1.2.5",
            "1.3.46.670589.33.1.4.1",
            "",
        ]),
        _ => "1.2.840.10008.1.2.1",
    };
    let meta = Writer {
        big: false,
        explicit: true,
    };
    let mut head = meta.element(tag(2, 2), b"UI", b"1.2.840.10008.5.1.4.1.1.4");
    head.extend(meta.element(tag(2, 3), b"UI", format!("1.2.{i}").as_bytes()));
    head.extend(meta.element(tag(2, 16), b"UI", syntax.as_bytes()));
    let mut b = vec![0; 128];
    b.extend(b"DICM");
    b.extend(meta.element(tag(2, 0), b"UL", &(head.len() as u32).to_le_bytes()));
    b.extend(head);
    b.extend(body);
    b
}
