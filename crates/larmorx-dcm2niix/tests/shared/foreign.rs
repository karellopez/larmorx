// SPDX-License-Identifier: Apache-2.0
//! Philips PAR/REC and ECAT 7 files made from nothing, the same ones everywhere: seeded whole numbers and
//! the decimals written from them. `validation/investigations/dcm2niix/made_foreign.py` makes larger sets.

use std::fmt::Write as _;

use super::made::Rng;

/// A scan of a PAR file.
#[derive(Clone, Debug)]
pub struct Scan {
    pub version: &'static str,
    pub name: &'static str,
    pub slices: usize,
    pub dynamics: usize,
    pub echoes: usize,
    /// b-values and directions.
    pub gradients: [usize; 2],
    pub kinds: Vec<usize>,
    /// What the file calls its slices: 1 transverse, 2 sagittal, 3 coronal.
    pub orient: usize,
    /// Hundredths of a degree about AP, FH and RL.
    pub angles: [i32; 3],
    /// Hundredths of a mm: where the first slice's middle is, and the way to the next (AP, FH, RL).
    pub first: [i32; 3],
    pub step: [i32; 3],
    /// The stack's middle in the file's top; `None`: that of the slices.
    pub centre: Option<[i32; 3]>,
    pub bits: usize,
    /// Every slice a scale of its own.
    pub scales: bool,
    /// The slices from the last to the first.
    pub down: bool,
}

pub const COLUMNS: usize = 5;
pub const LINES: usize = 4;

impl Default for Scan {
    fn default() -> Scan {
        Scan {
            version: "4.2",
            name: "WIP EPI",
            slices: 3,
            dynamics: 1,
            echoes: 1,
            gradients: [1, 1],
            kinds: vec![0],
            orient: 1,
            angles: [0; 3],
            first: [1000, -2000, 500],
            step: [0, 400, 0],
            centre: None,
            bits: 16,
            scales: false,
            down: false,
        }
    }
}

fn hundredths(v: i32) -> String {
    let sign = if v < 0 { "-" } else { "" };
    format!("{sign}{}.{:02}", v.abs() / 100, v.abs() % 100)
}

impl Scan {
    /// The text file and the voxels.
    pub fn files(&self, r: &mut Rng) -> [Vec<u8>; 2] {
        let old = self.version.starts_with('3');
        let last = self.slices as i32 - 1;
        let middle = [0, 1, 2].map(|i| self.first[i] + self.step[i] * last / 2);
        let [ap, fh, rl] = self.centre.unwrap_or(middle).map(hundredths);
        let angles = self.angles.map(hundredths);
        let mut text = format!(
            "# === DATA DESCRIPTION FILE ===\n#\n# CLINICAL TRYOUT             Research image export tool     V{}\n#\n",
            self.version
        );
        let mut told = |key: &str, value: String| {
            writeln!(text, ".    {key:<35}:   {value}").unwrap();
        };
        told("Patient name", "a phantom".into());
        told("Examination name", "study".into());
        told("Protocol name", self.name.into());
        told("Examination date/time", "2014.02.14 / 09:00:57".into());
        told("Series Type", "Image   MRSERIES".into());
        told("Acquisition nr", "7".into());
        told("Max. number of cardiac phases", "1".into());
        told("Max. number of echoes", self.echoes.to_string());
        told("Max. number of slices/locations", self.slices.to_string());
        told("Max. number of dynamics", self.dynamics.to_string());
        told("Max. number of mixes", "1".into());
        told("Patient position", "Head First Supine".into());
        told("Technique", "FEEPI".into());
        told("Repetition time [ms]", "2500.000".into());
        if old {
            told("Image pixel size [8 or 16 bits]", self.bits.to_string());
            told("Recon resolution (x, y)", format!("{COLUMNS} {LINES}"));
            told("Slice thickness [mm]", "3.00".into());
            told("Slice gap [mm]", "1.00".into());
        }
        told("Angulation midslice(ap,fh,rl)[degr]", angles.join("  "));
        told(
            "Off Centre midslice(ap,fh,rl) [mm]",
            format!("{ap}  {fh}  {rl}"),
        );
        told(
            "Max. number of diffusion values",
            self.gradients[0].to_string(),
        );
        told(
            "Max. number of gradient orients",
            self.gradients[1].to_string(),
        );
        text += "#\n#  sl ec  dyn ph ty    idx pix scan% rec size\n\n";
        let (mut voxels, mut n) = (Vec::new(), 0);
        let mut scale = ["2.50602", "4.28404e-003"].map(str::to_owned);
        for &kind in &self.kinds {
            for echo in 1..=self.echoes {
                for b in 1..=self.gradients[0] {
                    for gradient in 1..=if b > 1 { self.gradients[1] } else { 1 } {
                        for dynamic in 1..=self.dynamics {
                            for k in 0..self.slices {
                                let k = if self.down { self.slices - 1 - k } else { k };
                                if self.scales || (n == 0 && r.chance(50)) {
                                    scale[0] = format!("{}.{:05}", 1 + r.below(4), r.below(99_999));
                                }
                                let place = [0, 1, 2]
                                    .map(|i| hundredths(self.first[i] + self.step[i] * k as i32));
                                let inter = if kind == 0 { "0.00000" } else { "-512.50000" };
                                let head = format!("{} {echo} {dynamic} 1 {kind} 2 {n}", k + 1);
                                let values = format!("{inter} {} {} 1070 1860", scale[0], scale[1]);
                                let places = format!("{} {}", angles.join(" "), place.join(" "));
                                let te = hundredths(460 * echo as i32);
                                let begins = hundredths(250 * (dynamic as i32 - 1));
                                let weight = if b > 1 { "1000.00" } else { "0.00" };
                                let orient = self.orient;
                                let line = if old {
                                    format!(
                                        "{head} {values} {places} 0 {orient} 0 2 3.750 2.500 {te} {begins} 0.00 {weight} 1 90.00"
                                    )
                                } else {
                                    let mut line = format!(
                                        "{head} {} 62 {COLUMNS} {LINES} {values} {places} 3.000 1.000 0 {orient} 0 2 3.750 2.500 {te} {begins} 0.00 {weight} 0 90.00 0 0 0 39 0.0",
                                        self.bits
                                    );
                                    if self.version != "4" {
                                        let of = |i: usize| match b {
                                            1 => "0.000".to_owned(),
                                            _ => format!(
                                                "0.{:03}",
                                                100 + 37 * (gradient * (i + 2) % 23)
                                            ),
                                        };
                                        write!(
                                            line,
                                            " {b} {gradient} 8 0 {} {} {}",
                                            of(0),
                                            of(1),
                                            of(2)
                                        )
                                        .unwrap();
                                    }
                                    if self.version == "4.2" {
                                        line += " 1";
                                    }
                                    line
                                };
                                writeln!(text, "  {line}").unwrap();
                                for _ in 0..COLUMNS * LINES {
                                    let v = r.below(if self.bits == 8 { 256 } else { 4096 }) as u16;
                                    voxels.extend_from_slice(&v.to_le_bytes()[..self.bits / 8]);
                                }
                                n += 1;
                            }
                        }
                    }
                }
            }
        }
        [text.into_bytes(), voxels]
    }

    fn any(r: &mut Rng) -> Scan {
        let kinds: [&[usize]; 7] = [
            &[0],
            &[0],
            &[0, 3],
            &[0, 1, 2, 3],
            &[11],
            &[0, 18],
            &[16, 17],
        ];
        let orient = 1 + r.below(3);
        let turned = r.chance(60);
        Scan {
            version: r.pick(&["3", "4", "4.1", "4.2", "4.2"]),
            name: r.pick(&[
                "WIP EPI",
                "fMRI rest eyes open run 2",
                "x_y",
                "a_word_of_more_than_fifty_letters_as_some_people_write_them_in_a_name",
            ]),
            slices: 1 + r.below(4),
            dynamics: 1 + r.below(3),
            echoes: 1 + r.below(2),
            gradients: r.pick(&[[1, 1], [1, 1], [2, 3]]),
            kinds: r.pick(&kinds).to_vec(),
            orient: if r.chance(90) { orient } else { 1 + orient % 3 },
            angles: [0; 3].map(|_| {
                if turned {
                    r.below(4000) as i32 - 2000
                } else {
                    0
                }
            }),
            first: [0; 3].map(|_| r.below(9000) as i32 - 4500),
            step: match orient {
                1 => [0, r.pick(&[400, -400]), 0],
                2 => [0, 0, r.pick(&[400, -400])],
                _ => [r.pick(&[400, -400]), 0, 0],
            },
            centre: r.chance(15).then_some([1200, -300, 40]),
            bits: r.pick(&[16, 16, 8]),
            scales: r.chance(30),
            down: r.chance(25),
        }
    }
}

/// An ECAT 7 file.
#[derive(Clone, Debug)]
pub struct Pet {
    /// The frames' numbers in the order of the file's lists.
    pub frames: Vec<i32>,
    pub deleted: Option<i32>,
    /// Every frame a scale of its own.
    pub scales: bool,
    pub size: [i16; 3],
    pub tilt: f32,
}

/// ms: each frame's beginning and how long it lasts.
pub fn frame_times(n: i32) -> [i32; 2] {
    [n * (n - 1) / 2 * 1000, n * 1000]
}

pub fn frame_scale(pet: &Pet, n: i32) -> f32 {
    if pet.scales { n as f32 * 0.25 } else { 0.5 }
}

impl Pet {
    pub fn file(&self, r: &mut Rng) -> Vec<u8> {
        let mut main = vec![0u8; 512];
        let mut put = |at: usize, bytes: &[u8]| main[at..at + bytes.len()].copy_from_slice(bytes);
        put(0, b"MATRIX72v");
        put(46, &72i16.to_be_bytes());
        put(48, &962i16.to_be_bytes());
        put(50, &7i16.to_be_bytes());
        put(66, b"F-18");
        put(74, &6586.0f32.to_be_bytes());
        put(78, b"FDG");
        put(110, &self.tilt.to_be_bytes());
        put(144, &2.0f32.to_be_bytes());
        put(154, b"brain^PET");
        put(166, b"id 12");
        put(182, b"a phantom of two halves");
        put(296, b"study of the brain 1");
        put(458, &370.5f32.to_be_bytes());
        let words = |v: &[i32]| v.iter().flat_map(|v| v.to_be_bytes()).collect::<Vec<u8>>();
        let mut blocks: Vec<(usize, Vec<u8>)> = vec![(1, main)];
        let [x, y, z] = self.size.map(|n| n as usize);
        let (mut block, mut at) = (3, 2);
        let lists: Vec<&[i32]> = self.frames.chunks(31).collect();
        for (i, list) in lists.iter().enumerate() {
            let mut entries = Vec::new();
            for &n in *list {
                let last = block + (x * y * z * 2).div_ceil(512);
                let status = if self.deleted == Some(n) { -1 } else { 1 };
                entries.extend([n | 1 << 16 | 1 << 24, block as i32, last as i32, status]);
                let mut head = vec![0u8; 512];
                let mut put = |at: usize, b: &[u8]| head[at..at + b.len()].copy_from_slice(b);
                for (k, v) in [6, 3, self.size[0], self.size[1], self.size[2]]
                    .iter()
                    .enumerate()
                {
                    put(2 * k, &v.to_be_bytes());
                }
                put(26, &frame_scale(self, n).to_be_bytes());
                for (k, v) in [0.25f32, 0.25, 0.5].iter().enumerate() {
                    put(34 + 4 * k, &v.to_be_bytes());
                }
                let [begins, lasts] = frame_times(n);
                put(46, &lasts.to_be_bytes());
                put(50, &begins.to_be_bytes());
                blocks.push((block, head));
                let voxels =
                    (0..x * y * z).flat_map(|_| (r.below(3000) as i16 - 500).to_be_bytes());
                blocks.push((block + 1, voxels.collect()));
                block = last + 1;
            }
            let next = if i + 1 < lists.len() { block } else { 2 };
            let mut list = vec![31 - list.len() as i32, next as i32, 0, list.len() as i32];
            list.append(&mut entries);
            blocks.push((at, words(&list)));
            (at, block) = (block, block + 1);
        }
        let mut out = vec![0u8; block * 512];
        for (at, bytes) in blocks {
            let from = (at - 1) * 512;
            out[from..from + bytes.len()].copy_from_slice(&bytes);
        }
        out
    }

    fn any(r: &mut Rng) -> Pet {
        let n = r.pick(&[1, 2, 5, 33]);
        let mut frames: Vec<i32> = (1..=n).collect();
        if r.chance(25) {
            frames.reverse();
        }
        Pet {
            deleted: (n > 1 && r.chance(25)).then_some(2),
            frames,
            scales: r.chance(50),
            size: r.pick(&[[4, 3, 2], [5, 5, 3], [16, 16, 2]]),
            tilt: if r.chance(20) { 12.5 } else { 0.0 },
        }
    }
}

/// The files of folder `i`: a scan of its own.
pub fn folder(i: usize) -> Vec<(String, Vec<u8>)> {
    let mut r = Rng(0x7a12 + i as u64);
    if i % 4 == 3 {
        let pet = Pet::any(&mut r);
        return vec![("scan.v".into(), pet.file(&mut r))];
    }
    let scan = Scan::any(&mut r);
    let [text, voxels] = scan.files(&mut r);
    vec![("scan.PAR".into(), text), ("scan.REC".into(), voxels)]
}
