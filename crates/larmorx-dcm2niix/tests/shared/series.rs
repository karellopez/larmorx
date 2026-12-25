// SPDX-License-Identifier: Apache-2.0
//! Folders of small DICOM series made from seeded whole numbers: the same files everywhere. Slices in
//! any orientation and order, several volumes, uneven, missing and doubled ones, tilted gantries, scales
//! of their own, floats, diffusion directions, positron emission frames, drawn regions, the makers'
//! protocols, and files of one series with one other key.
//! `validation/investigations/dcm2niix/made_series.py` makes larger sets of the same kind.

use super::made::{Rng, Writer, tag};
use super::told;

const PLAIN: Writer = Writer {
    big: false,
    explicit: true,
};

/// One file's elements.
#[derive(Clone, Default)]
struct File(Vec<(u32, [u8; 2], Vec<u8>)>);

impl File {
    fn set(&mut self, group: u32, element: u32, vr: &[u8; 2], value: impl AsRef<[u8]>) {
        let tag = tag(group, element);
        self.0.retain(|e| e.0 != tag);
        self.0.push((tag, *vr, value.as_ref().to_vec()));
    }

    fn text(&mut self, group: u32, element: u32, value: &str) {
        self.set(group, element, b"LO", value);
    }

    fn short(&mut self, group: u32, element: u32, value: u16) {
        self.set(group, element, b"US", value.to_le_bytes());
    }

    fn write(mut self, uid: &str) -> Vec<u8> {
        let mut meta = PLAIN.element(tag(2, 3), b"UI", uid.as_bytes());
        meta.extend(PLAIN.element(tag(2, 0x10), b"UI", b"1.2.840.10008.1.2.1"));
        let len = (meta.len() as u32).to_le_bytes();
        let mut out = vec![0; 128];
        out.extend_from_slice(b"DICM");
        out.extend(PLAIN.element(tag(2, 0), b"UL", &len));
        out.extend(meta);
        self.0.sort_by_key(|e| (e.0 & 0xffff, e.0 >> 16));
        for (tag, vr, value) in self.0 {
            out.extend(PLAIN.element(tag, &vr, &value));
        }
        out
    }
}

fn numbers(v: &[f64]) -> String {
    let text: Vec<String> = v.iter().map(|v| format!("{v:.6}")).collect();
    text.join("\\")
}

fn floats(v: &[f64]) -> Vec<u8> {
    v.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// A header in Siemens' own form.
fn csa(tags: &[(&str, Vec<String>)]) -> Vec<u8> {
    let mut out = b"SV10\x04\x03\x02\x01".to_vec();
    out.extend((tags.len() as u32).to_le_bytes());
    out.extend(77u32.to_le_bytes());
    for (name, items) in tags {
        let mut field = name.as_bytes().to_vec();
        field.resize(64, 0);
        out.extend(field);
        for n in [items.len() as u32, 0x4e55, 0, items.len() as u32, 77] {
            out.extend(n.to_le_bytes());
        }
        for item in items {
            let len = item.len() as u32;
            for n in [len, len, 77, len] {
                out.extend(n.to_le_bytes());
            }
            out.extend(item.as_bytes());
            out.resize(out.len().next_multiple_of(4), 0);
        }
    }
    // (The items begin at a multiple of four: 16 bytes of head, 84 of a tag, 16 of an item.)
    out
}

fn siemens_protocol(r: &mut Rng) -> Vec<u8> {
    let sequence = r.pick(&[
        "tfl",
        "ep2d_bold",
        "ep2d_diff",
        "tse_vfl",
        "gre_field_mapping",
        "gre",
        "tse",
        "b1map",
        "haste",
        "fairest",
    ]);
    let mut text = format!(
        "### ASCCONV BEGIN ###\ntSequenceFileName = \"\"%SiemensSeq%\\{sequence}\"\"\ntProtocolName = \"\"rescued\"\"\nsSliceArray.ucMode = 0x{}\nlDelayTimeInTR = {}\nalTI[0] = 900000\nlContrasts = {}\n",
        r.pick(&[1, 2, 4]),
        r.pick(&[0, 500_000]),
        r.pick(&[1, 4]),
    );
    if r.chance(40) {
        text += "alTI[1] = 2500000\n";
    }
    text += "### ASCCONV END ###\n";
    csa(&[
        ("Other", vec!["1.5".into()]),
        ("MrPhoenixProtocol", vec![text]),
    ])
}

/// GE's protocol: a gzip member whose one block is stored.
fn ge_protocol(r: &mut Rng, slices: usize) -> Vec<u8> {
    let text = format!(
        "\nset SLICEORDER \"{}\"\nset VIEWORDER \"1\"\nset MBACCEL \"{}\"\nset NOSLC \"{slices}\"\nset DELACQ \"Minimum\"\nset DELACQNOAV \"{}\"\nset PSEQ \"{}\"\nset IOPT \"{}\"\n",
        r.below(2),
        r.pick(&[1, 1, 2]),
        r.pick(&["0.0", "0.5"]),
        r.pick(&["Gradient Echo", "Spin Echo", "FSE"]),
        r.pick(&["EDR, FMRI", "EDR, MPh", "MPhVar", "DIFF", "EPI"]),
    );
    let len = text.len() as u16;
    let mut packed = vec![31, 139, 8, 0, 0, 0, 0, 0, 0, 3, 1];
    packed.extend(len.to_le_bytes());
    packed.extend((!len).to_le_bytes());
    packed.extend(text.as_bytes());
    packed.extend([0; 4]); // the checksum, which nobody reads
    packed.extend(u32::from(len).to_le_bytes());
    let mut out = (packed.len() as u32).to_le_bytes().to_vec();
    out.extend(packed);
    out
}

/// What the files of a folder share.
struct Study {
    maker: &'static str,
    scanning: &'static str,
    variant: &'static str,
    encoding: &'static str,
    lying: &'static str,
}

/// Directions along rows and columns whose lengths are 1 in every number format.
const DIRECTIONS: [[f64; 6]; 8] = [
    [1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
    [1.0, 0.0, 0.0, 0.0, 0.8, 0.6],
    [0.0, 1.0, 0.0, 0.0, 0.0, -1.0],
    [1.0, 0.0, 0.0, 0.0, 0.0, -1.0],
    [0.8, 0.6, 0.0, -0.6, 0.8, 0.0],
    [-1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
    [0.6, 0.0, 0.8, 0.0, 1.0, 0.0],
    [0.0, 0.96, 0.28, 0.0, -0.28, 0.96],
];

/// The files of series `number`.
fn series(r: &mut Rng, study: &Study, number: usize) -> Vec<File> {
    let maker = study.maker;
    let slices = r.pick(&[1, 2, 3, 4, 6]);
    let volumes = r.pick(&[1, 1, 1, 2, 3]);
    let kind = r.pick(&["MR", "MR", "MR", "MR", "CT", "CT", "PT", ""]);
    let direction = r.pick(&DIRECTIONS);
    let [a, b, c, d, e, f] = direction;
    let normal = [b * f - c * e, c * d - a * f, a * e - b * d];
    let (width, height) = r.pick(&[(6usize, 4usize), (8, 8), (4, 5)]);
    let half = |r: &mut Rng| 0.5 + r.below(5) as f64 / 2.0;
    let size = [half(r), half(r), 1.0 + half(r)];
    let origin = [0; 3].map(|_| r.below(160) as f64 - 80.25);
    let sign = r.pick(&[1.0, -1.0]);
    let tilted = kind == "CT" && r.chance(60);
    let slant = if tilted {
        r.pick(&[0.25, -0.25, 0.4, -0.45]) * size[2]
    } else {
        0.0
    };
    let step = [0, 1, 2].map(|i| sign * size[2] * normal[i] + slant * direction[3 + i]);
    let uneven = slices > 2 && r.chance(12);
    let mut at = 0.0;
    let mut places = Vec::new();
    for _ in 0..slices {
        places.push(at);
        at += if uneven && r.chance(40) { 2.5 } else { 1.0 };
    }
    let mut order: Vec<(usize, usize)> = (0..volumes)
        .flat_map(|v| (0..slices).map(move |s| (v, s)))
        .collect();
    let how = r.below(12);
    match how {
        0 | 1 => order.sort_by_key(|&(v, s)| (s, v)),
        2 => order.sort_by_key(|&(v, s)| (v, slices - s)),
        3 => order.sort_by_key(|&(v, s)| (v, s % 2, s)),
        4 => order.sort_by_key(|&(v, s)| (v * 7 + s * 5) % 11),
        _ => {}
    }
    if order.len() > 3 && r.chance(8) {
        order.remove(r.below(order.len()));
    }
    let philips = maker.starts_with("Philips");
    let scales = r.chance(if philips || kind == "PT" { 50 } else { 10 });
    let diffusion = volumes > 1 && kind == "MR" && r.chance(50);
    let (signed, bits) = (r.below(2) as u16, r.pick(&[12u16, 16, 16]));
    let three_d = r.chance(30);
    let regions = r.chance(8);
    let protocol = r.pick(&["t1_mprage", "ep2d bold/rest", "", "AX T2 FLAIR", "a$b:c"]);
    let sequence = r.pick(&["*tfl3d1", "ep_b1000", "_fl2d1", "epfid2d1_64", "*tir2d1"]);
    let image_type = r.pick(&[
        "ORIGINAL\\PRIMARY\\M\\ND",
        "ORIGINAL\\PRIMARY\\M_FFE\\M\\FFE",
        "DERIVED\\PRIMARY\\ADC",
        "ORIGINAL\\PRIMARY\\P\\ND",
    ]);
    let siemens = maker == "SIEMENS";
    let ge = maker.starts_with("GE");
    let text = (siemens && r.chance(60)).then(|| siemens_protocol(r));
    let block = (ge && r.chance(80)).then(|| ge_protocol(r, slices));
    let software = match maker {
        "SIEMENS" => r.pick(&["syngo MR B17", "syngo MR E11", "syngo MR XA30"]),
        _ if ge => r.pick(&[
            "27\\LX\\MR Software release:RX27.0_R02_1831.a",
            "28\\LX\\MR29.1_EA_2039.g",
            "30\\LX\\SIGNA_LX1.MR30.0_R01_2236.d",
        ]),
        _ => "5.1.7",
    };
    let tr = r.pick(&["2000", "9.5", "0"]);
    let told = r.chance(70);
    let began = r.pick(&[101_010, 235_950, 80_000]);
    let mut files = Vec::new();
    for (k, &(v, s)) in order.iter().enumerate() {
        let mut o = File::default();
        let place = [0, 1, 2].map(|i| origin[i] + step[i] * places[s]);
        let mut seconds = began * 10 + v * 25 + s * 3;
        if seconds % 1000 >= 600 {
            seconds += 400;
        }
        o.text(8, 8, image_type);
        o.text(8, 0x20, "20240102");
        o.text(8, 0x22, "20240102");
        o.text(8, 0x30, "101010");
        o.text(8, 0x32, &format!("{:06}.{}", seconds / 10, seconds % 10));
        if !kind.is_empty() {
            o.text(8, 0x60, kind);
        }
        o.text(8, 0x70, maker);
        o.text(8, 0x103e, &format!("series {number}"));
        o.text(0x10, 0x10, "Made^Up");
        o.text(0x18, 0x20, study.scanning);
        o.text(0x18, 0x21, study.variant);
        o.text(0x18, 0x23, if three_d { "3D" } else { "2D" });
        o.text(0x18, 0x24, sequence);
        o.text(0x18, 0x50, &numbers(&size[2..]));
        o.text(0x18, 0x80, tr);
        o.text(0x18, 0x81, "3.5");
        o.text(0x18, 0x86, "1");
        o.text(0x18, 0x88, &numbers(&size[2..]));
        o.text(0x18, 0x1020, software);
        o.text(0x18, 0x1030, protocol);
        o.text(0x18, 0x1250, "HE1-4");
        o.text(0x18, 0x1312, study.encoding);
        o.text(0x18, 0x1314, "15");
        o.text(0x18, 0x5100, study.lying);
        if r.chance(50) {
            o.text(0x18, 0x22, if ge { "EPI_GEMS" } else { "EP" });
        }
        o.set(0x20, 0xd, b"UI", "1.2.3");
        o.set(0x20, 0xe, b"UI", format!("1.2.3.{number}"));
        o.text(0x20, 0x11, &number.to_string());
        o.text(0x20, 0x12, &(v + 1).to_string());
        if how != 5 {
            o.text(0x20, 0x13, &(k + 1).to_string());
        }
        o.text(0x20, 0x32, &numbers(&place));
        o.text(0x20, 0x37, &numbers(&direction));
        o.short(0x28, 2, 1);
        o.text(0x28, 4, "MONOCHROME2");
        o.short(0x28, 0x10, height as u16);
        o.short(0x28, 0x11, width as u16);
        o.text(0x28, 0x30, &numbers(&[size[1], size[0]]));
        o.short(0x28, 0x100, 16);
        o.short(0x28, 0x101, bits);
        o.short(0x28, 0x103, signed);
        if scales {
            let slope = 0.5 + r.below(8) as f64 / 8.0;
            o.text(0x28, 0x1053, &numbers(&[slope]));
            o.text(0x28, 0x1052, &numbers(&[-(r.below(3) as f64)]));
        }
        if tilted && told {
            o.text(0x18, 0x1120, "14.0");
        }
        if kind == "PT" {
            o.text(0x54, 0x1300, &(1000 * v + 10).to_string());
            o.text(0x18, 0x1242, "1000");
        }
        let weight = [0, 1000, 700][v];
        let turn = [[0.0, 0.0, 0.0], [0.6, 0.8, 0.0], [0.0, 0.28, -0.96]][v];
        if let Some(text) = &text {
            o.text(0x29, 0x10, "SIEMENS CSA HEADER");
            o.set(0x29, 0x1020, b"OB", text);
        }
        if siemens && diffusion {
            o.text(0x19, 0x10, "SIEMENS MR HEADER");
            o.text(0x19, 0x100c, &weight.to_string());
            if weight > 0 {
                o.set(0x19, 0x100e, b"FD", floats(&turn));
            }
        }
        if ge {
            o.text(0x19, 0x10, "GEMS_ACQU_01");
            o.text(0x21, 0x10, "GEMS_RELA_01");
            o.text(0x19, 0x109c, "epi");
            o.set(0x21, 0x104f, b"SS", (slices as u16).to_le_bytes());
            o.text(0x21, 0x105e, &numbers(&[v as f64 * 2.0 + s as f64 * 0.1]));
            if let Some(block) = &block {
                o.text(0x25, 0x10, "GEMS_SERS_01");
                o.set(0x25, 0x101b, b"OB", block);
            }
            if diffusion {
                o.text(0x43, 0x10, "GEMS_PARM_01");
                o.text(0x43, 0x1039, &format!("{weight}\\8\\0\\0"));
                for (i, t) in turn.iter().enumerate() {
                    o.text(0x19, 0x10bb + i as u32, &numbers(&[*t]));
                }
                o.text(0x19, 0x10e0, "6");
            }
        }
        if philips {
            o.text(0x2001, 0x10, "Philips Imaging DD 001");
            o.text(0x2005, 0x10, "Philips MR Imaging DD 001");
            let scale = if scales { r.below(9) as f32 } else { 2.0 };
            o.set(0x2005, 0x100e, b"FL", (0.25 + scale / 8.0).to_le_bytes());
            o.text(0x20, 0x100, &(v + 1).to_string());
            if diffusion {
                o.set(0x2001, 0x1003, b"FL", (weight as f32).to_le_bytes());
                for (i, t) in turn.iter().enumerate() {
                    let t = (*t as f32).to_le_bytes();
                    o.set(0x2005, 0x10b0 + i as u32, b"FL", t);
                }
            }
        }
        if !(siemens || ge || philips) && diffusion {
            o.set(0x18, 0x9087, b"FD", floats(&[f64::from(weight)]));
            if weight > 0 {
                o.set(0x18, 0x9089, b"FD", floats(&turn));
            }
        }
        if regions {
            o.short(0x6000, 0x10, height as u16);
            o.short(0x6000, 0x11, width as u16);
            o.text(0x6000, 0x40, "G");
            o.set(0x6000, 0x50, b"SS", [1, 0, 1, 0]);
            o.short(0x6000, 0x100, 1);
            o.short(0x6000, 0x102, 0);
            let drawn = (width * height).div_ceil(16) * 2;
            let drawn: Vec<u8> = (0..drawn).map(|_| r.below(256) as u8).collect();
            o.set(0x6000, 0x3000, b"OW", drawn);
        }
        let most = if bits == 12 { 2000 } else { 30000 };
        let pixels = (0..width * height).flat_map(|_| (r.below(most) as u16).to_le_bytes());
        let pixels: Vec<u8> = pixels.collect();
        o.set(0x7fe0, 0x10, b"OW", pixels);
        files.push(o);
    }
    if r.chance(10) && !files.is_empty() {
        files.push(files[r.below(files.len())].clone()); // twice
    }
    if r.chance(45) {
        another_key(r, &mut files);
    }
    files
}

/// Some of the files take another value of one key.
fn another_key(r: &mut Rng, files: &mut [File]) {
    let (group, element, value) = r.pick(&[
        (0x20, 0x11, "99"),
        (0x20, 0x0e, "1.2.3.99"),
        (0x20, 0x0d, "1.2.4"),
        (0x08, 0x20, "20240103"),
        (0x20, 0x12, "9"),
        (0x08, 0x08, "ORIGINAL\\PRIMARY\\P\\ND"),
        (0x18, 0x86, "2"),
        (0x18, 0x81, "7"),
        (0x18, 0x80, "2100"),
        (0x18, 0x1314, "30"),
        (0x18, 0x1250, "HE2"),
        (0x18, 0x1030, "another"),
        (0x18, 0x1060, "500"),
        (0x20, 0x4000, "Scale Factor: 2.000"),
    ]);
    let which = r.below(3);
    for (k, file) in files.iter_mut().enumerate() {
        if k % 3 == which || which == 2 && k % 2 == 0 {
            let vr = if value.starts_with("1.2") {
                b"UI"
            } else {
                b"LO"
            };
            file.set(group, element, vr, value);
        }
    }
}

/// Folder `i`'s files: their names, in no order, and their bytes.
pub fn folder(i: usize) -> Vec<(String, Vec<u8>)> {
    made(i, false)
}

/// The same with much more told of each series (`told.rs`).
pub fn told_folder(i: usize) -> Vec<(String, Vec<u8>)> {
    made(i, true)
}

/// Adds what a scanner tells to the files of a series.
fn tell(r: &mut Rng, maker: &str, files: &mut [File]) {
    let protocol = (maker == "SIEMENS" && r.chance(80)).then(|| {
        let lines = told::protocol(r);
        let text = format!("### ASCCONV BEGIN ###\n{lines}### ASCCONV END ###\n");
        csa(&[("MrPhoenixProtocol", vec![text])])
    });
    let elements = told::elements(r, maker);
    for file in files {
        for (group, element, vr, value) in &elements {
            file.set(*group, *element, vr, value);
        }
        if let Some(protocol) = &protocol {
            file.text(0x29, 0x10, "SIEMENS CSA HEADER");
            file.set(0x29, 0x1020, b"OB", protocol);
        }
    }
}

fn made(i: usize, told: bool) -> Vec<(String, Vec<u8>)> {
    made_with(i, told, |_, _| ())
}

fn made_with(i: usize, told: bool, change: impl Fn(usize, &mut File)) -> Vec<(String, Vec<u8>)> {
    let r = &mut Rng(i as u64 * 6151 + 5);
    let study = Study {
        maker: r.pick(&[
            "SIEMENS",
            "SIEMENS",
            "GE MEDICAL SYSTEMS",
            "GE MEDICAL SYSTEMS",
            "Philips Medical Systems",
            "Philips Medical Systems",
            "TOSHIBA",
            "Canon",
            "UIH",
            "Bruker",
            "Nobody",
        ]),
        scanning: r.pick(&["EP\\GR", "EP\\SE", "GR\\IR", "SE", "EP\\RM"]),
        variant: r.pick(&["SK", "SP\\MP", "SS", "SK\\SP"]),
        encoding: r.pick(&["ROW", "COL", "COL"]),
        lying: r.pick(&["HFS", "HFS", "FFS", ""]),
    };
    let mut files = Vec::new();
    for number in 0..1 + r.below(2) {
        let mut its = series(r, &study, 4 + 3 * number);
        if told {
            tell(r, study.maker, &mut its);
        }
        for (k, file) in its.iter_mut().enumerate() {
            change(k, file);
        }
        files.extend(its);
    }
    let mut names: Vec<usize> = (0..files.len()).collect();
    for k in (1..names.len()).rev() {
        names.swap(k, r.below(k + 1));
    }
    let named = files.into_iter().zip(names).enumerate();
    named
        .map(|(k, (file, name))| {
            (
                format!("{name:03}.dcm"),
                file.write(&format!("1.2.3.4.{k}")),
            )
        })
        .collect()
}

/// An element that tells something of a person: group, element, representation, value.
#[allow(dead_code)] // (one test's)
pub type Detail = (u32, u32, [u8; 2], Vec<u8>);

/// Folder `i`'s files with details in each of them: the sets take turns.
#[allow(dead_code)] // (one test's)
pub fn folder_of(i: usize, sets: &[&[Detail]]) -> Vec<(String, Vec<u8>)> {
    made_with(i, true, |k, file| {
        for (group, element, vr, value) in sets[k % sets.len()] {
            file.set(*group, *element, vr, value);
        }
    })
}

/// A sequence's value: one item with the elements given.
#[allow(dead_code)] // (one test's)
pub fn item(elements: &[Detail]) -> Vec<u8> {
    let mut inner = Vec::new();
    for (group, element, vr, value) in elements {
        inner.extend(PLAIN.element(tag(*group, *element), vr, value));
    }
    let mut out = tag(0xfffe, 0xe000).to_le_bytes().to_vec();
    out.extend((inner.len() as u32).to_le_bytes());
    out.extend(inner);
    out
}
