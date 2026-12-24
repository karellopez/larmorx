// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! The voxels of one file (`nii_loadImgXL` and what it calls, `nii_dicom.cpp`): stored as they
//! are, as run lengths or as JPEG; put in NIfTI's order, a mosaic as its slices, colours as planes,
//! each frame's own scale applied where a series' scales differ.
//!
//! A file's frames are read in the disk's order and each goes straight to its place in the image;
//! only a frame that must be changed on the way passes through a buffer of its own.

mod arrange;
mod jpeg_ls;
mod lossless;
mod lossy;
mod run_lengths;
mod source;

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use larmorx_core::defects::{self, Notice, Notices};

pub use arrange::{flip_image_rows, flip_rows, flip_slices, to_triplets};
pub(crate) use arrange::{scaled, swap};

use crate::code::{Compression, Manufacturer};
use crate::header::MAX_FRAMES;
use crate::message::{Messages, text};
use crate::nifti::{self, NiftiHeader};
use crate::{DicomHeader, Prefs, Volumes, orient};
use arrange::Colours;

/// An image: its header and its voxels, little endian, the first axis fastest; colours as three
/// planes a slice.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub header: NiftiHeader,
    pub voxels: Vec<u8>,
}

/// What reading a file's voxels gives. No image: the messages say why.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImageRead {
    pub image: Option<Image>,
    pub messages: Messages,
    pub notices: Vec<Notice>,
}

/// The image of the file `path`, whose header is `d` and whose frames' own values are `volumes`
/// (`None`: one scale and the disk's order for all). `varies`: the scales of the series' files, or
/// of the frames, differ, so the voxels become floats with their scale applied.
pub fn read_image(
    path: &Path,
    d: &DicomHeader,
    volumes: Option<&Volumes>,
    varies: bool,
    prefs: &Prefs,
) -> ImageRead {
    let mut load = Load::new(path, d, volumes, varies, prefs);
    let mut voxels = Vec::new();
    let header = load.plan().and_then(|plan| {
        voxels = vec![0; plan.header.image_bytes()];
        load.fill(&plan, &mut voxels)?;
        Some(plan.header)
    });
    load.end(header, |header| Image { header, voxels })
}

/// The bytes [`read_image`]'s voxels take, for [`read_image_into`]; `None` where the file has no
/// image NIfTI can hold.
pub fn image_bytes(d: &DicomHeader, varies: bool, prefs: &Prefs) -> Option<usize> {
    let plan = Load::new(Path::new(""), d, None, varies, prefs).plan()?;
    Some(plan.header.image_bytes())
}

/// [`read_image`] into `out`, which holds exactly the image's bytes: a series' file straight into its
/// place. Gives the image's header.
pub fn read_image_into(
    path: &Path,
    d: &DicomHeader,
    volumes: Option<&Volumes>,
    varies: bool,
    prefs: &Prefs,
    out: &mut [u8],
) -> (Option<NiftiHeader>, Messages, Vec<Notice>) {
    let mut load = Load::new(path, d, volumes, varies, prefs);
    let header = load.plan().and_then(|plan| {
        if plan.header.image_bytes() != out.len() {
            load.log.error(text![
                "The image of ",
                load.name,
                " has ",
                plan.header.image_bytes(),
                " bytes, not ",
                out.len(),
                "\n"
            ]);
            return None;
        }
        load.fill(&plan, out)?;
        Some(plan.header)
    });
    let mut kept = None;
    let read = load.end(header, |header| {
        kept = Some(header.clone());
        Image {
            header,
            voxels: Vec::new(),
        }
    });
    (kept, read.messages, read.notices)
}

/// A mosaic's tiles.
#[derive(Clone, Copy, Debug)]
struct Tiles {
    /// Slices of a mosaic.
    count: usize,
    across: usize,
    /// Bytes of a tile's row, of the mosaic's row, and between two rows of tiles.
    row: usize,
    line: usize,
    band: usize,
    rows: usize,
}

struct Plan {
    /// The image's header, its place still to be told.
    header: NiftiHeader,
    /// The frames as the file stores them.
    raw: NiftiHeader,
    frames: usize,
    tiles: Option<Tiles>,
    /// Whether each slice becomes floats with its scale applied.
    scaled: bool,
}

struct Load<'a> {
    path: &'a Path,
    name: &'a [u8],
    d: &'a DicomHeader,
    volumes: Option<&'a Volumes>,
    varies: bool,
    prefs: &'a Prefs,
    log: Messages,
    notices: Notices,
}

/// A file read at any place.
struct Stored {
    file: File,
    len: u64,
}

impl Stored {
    fn open(path: &Path) -> io::Result<Stored> {
        let file = File::open(path)?;
        let len = file.metadata()?.len();
        Ok(Stored { file, len })
    }

    /// `n` bytes from `at` on, fewer at the file's end.
    fn at(&mut self, at: u64, n: u64) -> Vec<u8> {
        let n = n.min(self.len.saturating_sub(at));
        let mut bytes = Vec::new();
        let read = self.file.seek(SeekFrom::Start(at));
        if read.is_ok() && bytes.try_reserve_exact(n as usize).is_ok() {
            let _ = (&self.file).take(n).read_to_end(&mut bytes);
        }
        bytes
    }
}

/// Where the frames come from.
enum Source {
    /// Stored as they are, one after the other from here on.
    Plain(File),
    /// ... these of them.
    Chosen(File, Vec<u32>),
    /// The bytes of all frames, in memory; missing ones are 0.
    Whole(Vec<u8>),
    /// One bit a voxel, 12 bits a voxel.
    Bits(Vec<u8>),
    Twelve(Vec<u8>),
    /// Two pixels in four bytes: their luminance and their common colour.
    Halved(File),
    /// Compressed frames that lie in several pieces each.
    Joined(Stored, Vec<Vec<(u64, u64)>>),
    /// Compressed frames: each one's place in the file and its length (0: to the file's end).
    Pieces(Stored, Vec<(u64, u64)>),
}

impl<'a> Load<'a> {
    fn new(
        path: &'a Path,
        d: &'a DicomHeader,
        volumes: Option<&'a Volumes>,
        varies: bool,
        prefs: &'a Prefs,
    ) -> Load<'a> {
        Load {
            path,
            name: path.as_os_str().as_encoded_bytes(),
            d,
            volumes,
            varies,
            prefs,
            log: Messages::default(),
            notices: Notices::new(prefs.defects),
        }
    }

    fn end(
        mut self,
        header: Option<NiftiHeader>,
        image: impl FnOnce(NiftiHeader) -> Image,
    ) -> ImageRead {
        let image = header.map(|mut header| {
            orient::set_place(
                self.d,
                self.d,
                &mut header,
                false,
                self.prefs,
                &mut self.log,
            );
            image(header)
        });
        ImageRead {
            image,
            messages: self.log,
            notices: self.notices.into_vec(),
        }
    }

    /// The image's size and type, and how its frames come there.
    fn plan(&mut self) -> Option<Plan> {
        let d = self.d;
        let mut h = orient::file_header(d, &mut self.log, &mut self.notices)?;
        orient::complete_header(d, d, &mut h, false, self.prefs, &mut self.log);
        let raw = h.clone();
        let frames = raw.slices();
        let mut tiles = None;
        if d.csa.mosaic_slices > 1 {
            tiles = Some(self.tiles(&mut h, frames)?);
        }
        let n = d.locations_in_acquisition;
        let slices = i32::from(h.dim[3]);
        if n > 1 && h.dim[0] < 4 && slices % n == 0 && slices > n {
            h.dim[4] = (slices / n) as i16;
            h.dim[3] = n as i16;
            h.dim[0] = 4;
        }
        // The original counts the voxels in 32 bits with their sign, and leaves an image of none.
        let [x, y] = [h.dim[1], h.dim[2]].map(i32::from);
        let voxels = x.wrapping_mul(y).wrapping_mul(h.slices() as i32);
        let mut scaled = self.varies && !d.is_float && (voxels > 0 || self.notices.fix());
        if scaled && h.datatype == nifti::RGB24 {
            self.notices
                .add(&defects::DCM_38, "colours whose scales differ");
            scaled = self.notices.reproduce();
        }
        if scaled {
            h.scl_slope = 1.0;
            h.scl_inter = 0.0;
            h.datatype = nifti::FLOAT32;
            h.bitpix = 32;
        }
        Some(Plan {
            header: h,
            raw,
            frames,
            tiles,
            scaled,
        })
    }

    /// A mosaic's tiles (`nii_demosaic`): `h` becomes the header of its slices.
    fn tiles(&mut self, h: &mut NiftiHeader, frames: usize) -> Option<Tiles> {
        let n = self.d.csa.mosaic_slices;
        let across = f64::from(n).sqrt().ceil() as i32;
        let mut down = across; // Siemens leaves empty rows of tiles, United Imaging does not
        if self.d.manufacturer == Manufacturer::Uih {
            down = (n as f32 / across as f32).ceil() as i32;
        }
        let [x, y, bits] = [h.dim[1], h.dim[2], h.bitpix].map(i32::from);
        let tiles = Tiles {
            count: n as usize,
            across: across as usize,
            row: (x / across * bits / 8).max(0) as usize,
            line: (x * bits / 8).max(0) as usize,
            band: ((i64::from(x) * i64::from(y) / i64::from(down)) as i32)
                .wrapping_mul(bits / 8)
                .max(0) as usize,
            rows: (y / down).max(0) as usize,
        };
        h.dim[1] = (x / across) as i16;
        h.dim[2] = (y / down) as i16;
        h.dim[3] = n as i16;
        let too_many = i16::try_from(n).is_err() || i16::try_from(frames).is_err();
        if h.dim[1] < 1 || h.dim[2] < 1 || too_many {
            self.notices.add(
                &defects::DCM_39,
                format!("a mosaic of {n} slices in {x} x {y} voxels"),
            );
            if self.notices.fix() {
                self.log.error(text![
                    "A mosaic of ",
                    n,
                    " slices does not fit in ",
                    x,
                    " x ",
                    y,
                    " voxels: ",
                    self.name,
                    "\n"
                ]);
                return None;
            }
        } else if frames > 1 {
            self.notices
                .add(&defects::DCM_39, "a file of several mosaics");
            if self.notices.fix() {
                h.dim[4] = frames as i16;
                h.dim[0] = 4;
            }
        }
        Some(tiles)
    }

    /// Reads the frames and puts every slice in its place.
    fn fill(&mut self, plan: &Plan, out: &mut [u8]) -> Option<()> {
        let raw = &plan.raw;
        let bytes = raw.slice_bytes();
        let mut source = self.source(plan)?;
        let slices = plan.header.slices();
        let order = self.order(slices);
        let to = plan.header.slice_bytes();
        let scales = plan.scaled.then(|| self.scales());
        let tiles = plan.tiles;
        // The slices of the file, sorted, with their places in the image.
        let mut places = order.as_deref().map(|o| {
            let mut p: Vec<(u32, u32)> = o.iter().zip(0..).map(|(&from, z)| (from, z)).collect();
            p.sort_unstable();
            p.into_iter().peekable()
        });
        let mut buffer = Vec::new();
        let mut tile = Vec::new();
        let mosaics = if tiles.is_some() && self.notices.reproduce() {
            1
        } else {
            plan.frames
        };
        for frame in 0..mosaics {
            let count = tiles.map_or(1, |t| t.count);
            if order.is_none() && tiles.is_none() && scales.is_none() {
                if let Some(place) = out.get_mut(frame * to..(frame + 1) * to) {
                    self.frame(&mut source, raw, frame, place)?;
                }
                continue;
            }
            buffer.resize(bytes, 0);
            self.frame(&mut source, raw, frame, &mut buffer)?;
            for k in 0..count {
                let slice = frame * count + k;
                let values = match tiles {
                    None => buffer.as_slice(),
                    Some(t) => {
                        t.cut(&buffer, k, &mut tile);
                        &tile
                    }
                };
                let mut put = |z: usize| {
                    let Some(place) = out.get_mut(z * to..(z + 1) * to) else {
                        return;
                    };
                    match &scales {
                        None => {
                            let n = values.len().min(place.len());
                            place[..n].copy_from_slice(&values[..n]);
                        }
                        Some(scales) => {
                            let scale = scales.get(z).copied().unwrap_or(scales[0]);
                            arrange::scaled(values, raw.datatype, scale, place);
                        }
                    }
                };
                match &mut places {
                    None => put(slice),
                    Some(places) => {
                        while let Some((_, z)) = places.next_if(|p| p.0 as usize == slice) {
                            put(z as usize);
                        }
                    }
                }
            }
        }
        Some(())
    }

    /// For each place of the image, the slice of the file that comes there (`nii_reorderSlicesX`).
    fn order(&mut self, slices: usize) -> Option<Vec<u32>> {
        let order = &self.volumes?.slice_order;
        if order.first().is_none_or(|&s| s < 0) || !(2..=MAX_FRAMES).contains(&slices) {
            return None;
        }
        if order.len() < slices {
            self.notices
                .add(&defects::DCM_18, "the order of some frames is not told");
        }
        let place = |z: usize| match order.get(z) {
            Some(&s) if (0..slices as i64).contains(&i64::from(s)) => s as u32,
            Some(&s) => {
                self.log
                    .error(text!["Re-ordered slice out-of-volume ", s, "\n"]);
                z as u32
            }
            None => z as u32,
        };
        Some((0..slices).map(place).collect())
    }

    /// Each slice's slope and intercept.
    fn scales(&mut self) -> Vec<[f32; 2]> {
        if let Some(v) = self.volumes
            && v.inten_scale.first().is_some_and(|&s| s != 0.0)
        {
            if v.rwv_scale.first().is_some_and(|&s| s != 0.0) {
                self.log.warning(text![
                    "Intensity scale/slope using 0028,1053 and 0028,1052\n"
                ]);
            }
            let pairs = v.inten_scale.iter().zip(&v.inten_intercept);
            return pairs.map(|(&slope, &inter)| [slope, inter]).collect();
        }
        vec![[self.d.inten_scale, self.d.inten_intercept]]
    }

    /// How a frame's colours come out of the file or its decoder.
    fn colours(&mut self, halved: bool) -> Colours {
        let d = self.d;
        let planar = match d.compression_scheme {
            Compression::JpegLossless | Compression::Jpeg2000 => true,
            Compression::JpegLossy | Compression::Rle | Compression::JpegLs if d.is_planar_rgb => {
                // The decoders give triplets whatever the file says.
                self.notices.add(
                    &defects::DCM_29,
                    "compressed colours of a file that calls them planar",
                );
                self.notices.reproduce()
            }
            _ => d.is_planar_rgb && !halved,
        };
        let ybr = d.compression_scheme != Compression::JpegLossy
            && d.photometric_interpretation.contains("YBR_FULL");
        if ybr {
            self.notices.add(
                &defects::DCM_28,
                "colours stored as luminance and chrominance",
            );
        }
        Colours {
            planar,
            ybr: ybr && self.notices.fix(),
        }
    }

    /// One frame as the image holds it: its voxels little endian, its colours as planes.
    fn frame(
        &mut self,
        source: &mut Source,
        raw: &NiftiHeader,
        i: usize,
        out: &mut [u8],
    ) -> Option<()> {
        let pixels = out.len() / raw.voxel_bytes().max(1);
        let mut halved = false;
        match source {
            Source::Plain(file) => {
                let read = file.read_exact(out);
                self.readable(read)?;
            }
            Source::Chosen(file, stored) => {
                let at = stored
                    .get(i)
                    .map_or(0, |&n| u64::from(n) * out.len() as u64);
                let read = file.seek(SeekFrom::Start(at));
                let read = read.and_then(|_| file.read_exact(out));
                self.readable(read)?;
            }
            Source::Whole(all) => {
                let from = (i * out.len()).min(all.len());
                let n = out.len().min(all.len() - from);
                out[..n].copy_from_slice(&all[from..from + n]);
                out[n..].fill(0);
            }
            Source::Bits(all) => arrange::bits(all, i * pixels, out),
            Source::Twelve(all) => arrange::twelve(all, i * pixels, out, self.notices.fix()),
            Source::Halved(file) => {
                let mut pairs = vec![0; pixels * 2];
                let read = file.read_exact(&mut pairs);
                self.readable(read)?;
                arrange::halved(&pairs, out);
                halved = true;
            }
            Source::Joined(stored, frames) => {
                let its = frames.get(i).map_or(&[][..], Vec::as_slice);
                let data: Vec<u8> = its.iter().flat_map(|&(at, n)| stored.at(at, n)).collect();
                self.decoded(&data, its.first().map_or(0, |p| p.0), raw, out)?;
            }
            Source::Pieces(stored, pieces) => match pieces.get(i) {
                Some(&(at, n)) => {
                    let lossless = self.d.compression_scheme == Compression::JpegLossless;
                    if self.prefs.verbose != 0 && lossless && n > 0 {
                        self.log
                            .out(text!["JPEG frame ", i, " has ", n, " bytes @ ", at, "\n"]);
                    }
                    let data = stored.at(at, if n == 0 { u64::MAX } else { n });
                    self.decoded(&data, at, raw, out)?;
                }
                None => out.fill(0),
            },
        }
        // Voxels of twelve bits are in this machine's order already (the original turns them too).
        let turned = self.d.bits_allocated >= 16 || self.notices.reproduce();
        if self.d.compression_scheme == Compression::None && !self.d.is_little_endian && turned {
            arrange::swap(out, raw.voxel_bytes());
        }
        if raw.datatype == nifti::RGB24 {
            let how = self.colours(halved);
            arrange::colours(out, how);
        }
        Some(())
    }

    fn readable(&mut self, read: io::Result<()>) -> Option<()> {
        if let Err(e) = &read {
            self.log.error(text![
                "Unable to read ",
                self.name,
                ": ",
                e.to_string(),
                "\n"
            ]);
        }
        read.ok()
    }
}

impl Tiles {
    /// Slice `k` of the mosaic.
    fn cut(&self, mosaic: &[u8], k: usize, out: &mut Vec<u8>) {
        let from = k / self.across * self.band + k % self.across * self.row;
        out.clear();
        for y in 0..self.rows {
            let at = from + y * self.line;
            match mosaic.get(at..at + self.row) {
                Some(row) => out.extend_from_slice(row),
                None => out.resize(out.len() + self.row, 0),
            }
        }
    }
}
