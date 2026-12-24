// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! Writing HDF5 files as HDF5 1.12.1 lays them out, for the calls ITK's transform writer makes
//! (`itkHDF5TransformIO.cxx`): a file created with library-version bounds 1.8 (superblock 2,
//! version-2 object headers with times, new-style compact groups), variable-length string
//! datasets, and floating-point datasets either contiguous or chunked with deflate.
//!
//! [`Writer`] replays HDF5's own sequence of allocations and object-header edits, so a file
//! written with the same calls has the same bytes as HDF5's, given the same object time and
//! the same compressed chunks. A group's ninth link converts it to dense storage, as HDF5 does
//! ([`dense`]): the links move to a fractal heap indexed by a version-2 B-tree, and the group's
//! header is condensed.

mod alloc;
mod btree;
mod dense;
mod encode;
mod gheap;
mod ohdr;

use alloc::{Mem, Space};
use btree::{ChunkBTree, ChunkRecord};
use dense::Dense;
use encode::{Native, WLayout, WType, empty_link_info};
use gheap::GlobalHeap;
use ohdr::ObjHeader;

use crate::error::{Error, Result};
use crate::source::UNDEF;

/// `H5O_MSG_FLAG_CONSTANT`.
const CONSTANT: u8 = 0x01;
/// `H5G_CRT_GINFO_MAX_COMPACT`, `H5G_CRT_GINFO_MIN_DENSE`.
const MAX_COMPACT: usize = 8;
const MIN_DENSE: u16 = 6;
/// `H5D_MINHDR_SIZE`.
const DATASET_HEADER: usize = 256;
/// `H5D_CHUNK_CACHE_NBYTES_DEFAULT`: chunks larger than this go straight to the file.
const CHUNK_CACHE: usize = 1024 * 1024;
/// The size of a version-2 superblock with 8-byte addresses.
const SUPERBLOCK: u64 = 48;

/// A group of the file being written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroupId(usize);

/// An object of the file being written that can hold attributes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectId(usize);

impl From<GroupId> for ObjectId {
    fn from(g: GroupId) -> Self {
        ObjectId(g.0)
    }
}

/// An attribute's value ([`Writer::attribute`]): text in a string of its own size, or numbers, one of them as a scalar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AttributeValue<'a> {
    Text(&'a [u8]),
    F64(&'a [f64]),
    F32(&'a [f32]),
    I32(&'a [i32]),
}

/// A dataset to write ([`Writer::dataset`]).
#[derive(Clone, Copy, Debug)]
pub struct Dataset<'a> {
    pub element: Element,
    /// The slowest dimension first; none for a scalar.
    pub dims: &'a [u64],
    /// The chunks' dimensions and the deflate level (`H5Pset_chunk`, `H5Pset_deflate`), or one contiguous block.
    pub chunks: Option<(&'a [u64], u32)>,
    /// The fill value of one element (`H5Pset_fill_value`), little-endian.
    pub fill: Option<&'a [u8]>,
    /// The elements, little-endian, or nothing for a dataset created and never written.
    pub data: Option<&'a [u8]>,
}

/// Floating-point values to store, in the precision to store them in.
#[derive(Clone, Copy, Debug)]
pub enum Floats<'a> {
    F32(&'a [f32]),
    F64(&'a [f64]),
}

impl Floats<'_> {
    fn len(&self) -> usize {
        match self {
            Floats::F32(v) => v.len(),
            Floats::F64(v) => v.len(),
        }
    }

    fn wtype(&self) -> WType {
        match self {
            Floats::F32(_) => WType::F32,
            Floats::F64(_) => WType::F64,
        }
    }

    /// Elements `start..end` as little-endian bytes.
    fn bytes(&self, start: usize, end: usize) -> Vec<u8> {
        match self {
            Floats::F32(v) => v[start..end].iter().flat_map(|x| x.to_le_bytes()).collect(),
            Floats::F64(v) => v[start..end].iter().flat_map(|x| x.to_le_bytes()).collect(),
        }
    }
}

/// How a dataset's values are stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Storage {
    /// One contiguous block (`H5D_CONTIGUOUS`, the default).
    Contiguous,
    /// Chunks of `chunk` elements compressed by deflate at `level` (`H5Pset_chunk`,
    /// `H5Pset_deflate`).
    Chunked { chunk: u64, level: u32 },
}

fn write_at(file: &mut std::fs::File, addr: u64, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::{Seek, SeekFrom, Write};
    file.seek(SeekFrom::Start(addr))?;
    file.write_all(bytes)
}

/// Copies the chunk at `scaled` (in chunks) of an array of `shape` into `block`, of the chunk's shape `edge`; what lies
/// beyond the array stays as it was.
fn copy_block(
    data: &[u8],
    shape: &[usize],
    edge: &[usize],
    scaled: &[usize],
    esize: usize,
    block: &mut [u8],
) {
    let rank = shape.len();
    let from: Vec<usize> = (0..rank).map(|a| scaled[a] * edge[a]).collect();
    let count: Vec<usize> = (0..rank).map(|a| edge[a].min(shape[a] - from[a])).collect();
    let run = count[rank - 1] * esize;
    let rows: usize = count[..rank - 1].iter().product();
    for row in 0..rows {
        let (mut rest, mut source, mut target) = (row, 0, 0);
        let (mut step, mut wide) = (shape[rank - 1], edge[rank - 1]);
        for a in (0..rank - 1).rev() {
            let k = rest % count[a];
            rest /= count[a];
            source += (from[a] + k) * step;
            target += k * wide;
            step *= shape[a];
            wide *= edge[a];
        }
        let source = (source + from[rank - 1]) * esize;
        let target = target * esize;
        block[target..target + run].copy_from_slice(&data[source..source + run]);
    }
}

/// What [`Writer::emit`] gives: the file's size, then its pieces.
enum Piece<'a> {
    Size(u64),
    At(u64, &'a [u8]),
}

/// The type of an array's elements ([`Writer::write_array`]), little-endian.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Element {
    F32,
    F64,
    /// An integer of `size` bytes (1, 2, 4 or 8).
    Int {
        size: u8,
        signed: bool,
    },
}

impl Element {
    fn wtype(self) -> WType {
        match self {
            Element::F32 => WType::F32,
            Element::F64 => WType::F64,
            Element::Int { size, signed } => WType::Int { size, signed },
        }
    }
}

/// Compresses one chunk into a zlib stream at a level, as `compress2` does for
/// `H5Z_filter_deflate`.
pub type Deflate = Box<dyn FnMut(&[u8], u32) -> Vec<u8>>;

/// The deflate the writer uses unless told otherwise: zlib-rs through flate2. Its streams
/// decompress to the same bytes as zlib-ng's (ITK's) but are not always the same streams.
pub fn zlib_rs_deflate(data: &[u8], level: u32) -> Vec<u8> {
    use std::io::Write;
    let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(level));
    e.write_all(data).expect("compression into memory");
    e.finish().expect("compression into memory")
}

#[derive(Clone, Debug)]
enum Kind {
    Group {
        linfo: usize,
        nlinks: usize,
        /// The number of links stored as link messages before the group turns dense.
        max_compact: usize,
        /// Index into `Writer::dense` once the group stores its links densely.
        dense: Option<usize>,
    },
    Dataset,
}

#[derive(Clone, Debug)]
struct Obj {
    oh: ObjHeader,
    kind: Kind,
}

/// An HDF5 file being written, as the HDF5 library holds it until it is closed.
pub struct Writer {
    space: Space,
    time: u32,
    objs: Vec<Obj>,
    gheap: GlobalHeap,
    btrees: Vec<ChunkBTree>,
    raw: Vec<(u64, Vec<u8>)>,
    /// The file the raw data go straight to ([`Writer::into_file`]), and what went wrong there.
    file: Option<(std::fs::File, std::io::Result<()>)>,
    dense: Vec<Dense>,
    deflate: Deflate,
}

impl Writer {
    /// `H5Fcreate` with library-version bounds 1.8: the superblock and the root group. Every
    /// object header gets `time` as its access, modification, change and birth time. Chunks
    /// are compressed by [`zlib_rs_deflate`].
    pub fn new(time: u32) -> Writer {
        Writer::with_deflate(time, Box::new(zlib_rs_deflate))
    }

    /// [`Writer::new`] with chunks compressed by `deflate`.
    pub fn with_deflate(time: u32, deflate: Deflate) -> Writer {
        let mut space = Space::new();
        let sb = space.alloc(Mem::Super, SUPERBLOCK);
        debug_assert_eq!(sb, 0);
        let mut w = Writer {
            space,
            time,
            objs: Vec::new(),
            gheap: GlobalHeap::default(),
            btrees: Vec::new(),
            raw: Vec::new(),
            file: None,
            dense: Vec::new(),
            deflate,
        };
        w.new_group(MAX_COMPACT);
        w
    }

    /// A writer whose raw data (chunks, contiguous values) go into `file` as they come and are not
    /// held; [`Writer::finish_file`] writes the rest.
    pub fn into_file(time: u32, file: std::fs::File) -> Writer {
        let mut w = Writer::new(time);
        w.file = Some((file, Ok(())));
        w
    }

    fn put_raw(&mut self, addr: u64, bytes: Vec<u8>) {
        match &mut self.file {
            None => self.raw.push((addr, bytes)),
            Some((file, state)) => {
                if state.is_ok() {
                    *state = write_at(file, addr, &bytes);
                }
            }
        }
    }

    /// The root group.
    pub fn root(&self) -> GroupId {
        GroupId(0)
    }

    /// `H5G__obj_create_real` for a new-style group: a header sized for the link info, the
    /// group info and four links of 8-character names. `max_compact` other than HDF5's
    /// default (8) is stored in the group info (`H5Pset_link_phase_change`).
    fn new_group(&mut self, max_compact: usize) -> usize {
        let ginfo_msg = Native::GroupInfo {
            phase: (max_compact != MAX_COMPACT).then_some((max_compact as u16, MIN_DENSE)),
        };
        let linfo = empty_link_info().raw_size() + 4;
        let ginfo = ginfo_msg.raw_size() + 4;
        let link = Native::Link {
            name: Vec::new(),
            addr: 0,
        }
        .raw_size()
            + 8
            + 4;
        let hint = linfo + ginfo + 4 * link;
        let mut oh = ObjHeader::create(&mut self.space, hint, self.time);
        let li = oh.append(&mut self.space, empty_link_info(), 0);
        oh.append(&mut self.space, ginfo_msg, CONSTANT);
        self.objs.push(Obj {
            oh,
            kind: Kind::Group {
                linfo: li,
                nlinks: 0,
                max_compact,
                dense: None,
            },
        });
        self.objs.len() - 1
    }

    /// `H5G_obj_insert`: a link message in a compact group; the ninth link converts the
    /// group to dense storage first (`H5G__dense_create`, every link message moved into it in
    /// header order, `H5O_msg_remove`); then the link info is rewritten.
    fn link(&mut self, parent: GroupId, name: &str, target: usize) -> Result<()> {
        let addr = self.objs[target].oh.addr();
        let Kind::Group {
            linfo,
            nlinks,
            max_compact,
            dense,
        } = self.objs[parent.0].kind
        else {
            return Err(Error::Write("not a group".into()));
        };
        let link = Native::Link {
            name: name.as_bytes().to_vec(),
            addr,
        };
        let dense = match dense {
            Some(d) => {
                self.dense[d].insert(&mut self.space, name.as_bytes(), &link.encode())?;
                Some(d)
            }
            None if nlinks < max_compact => {
                let p = &mut self.objs[parent.0];
                p.oh.append(&mut self.space, link, 0);
                p.oh.rewrite(linfo, empty_link_info());
                None
            }
            None => {
                let mut d = Dense::create(&mut self.space);
                for (n, a) in self.objs[parent.0].oh.links() {
                    let encoded = Native::Link {
                        name: n.clone(),
                        addr: a,
                    }
                    .encode();
                    d.insert(&mut self.space, &n, &encoded)?;
                }
                self.objs[parent.0].oh.remove_links(&mut self.space);
                d.insert(&mut self.space, name.as_bytes(), &link.encode())?;
                self.dense.push(d);
                Some(self.dense.len() - 1)
            }
        };
        let p = &mut self.objs[parent.0];
        if let Some(d) = dense {
            p.oh.rewrite(
                linfo,
                Native::LinkInfo {
                    fheap: self.dense[d].heap_addr,
                    name_bt2: self.dense[d].bt2_addr,
                },
            );
        }
        p.kind = Kind::Group {
            linfo,
            nlinks: nlinks + 1,
            max_compact,
            dense,
        };
        Ok(())
    }

    /// `H5Gcreate2`.
    pub fn create_group(&mut self, parent: GroupId, name: &str) -> Result<GroupId> {
        let g = self.new_group(MAX_COMPACT);
        self.link(parent, name, g)?;
        Ok(GroupId(g))
    }

    /// `H5Gcreate2` for a group that will hold links of these names. When HDF5's dense
    /// storage would need more than what the writer covers (a fractal heap's first direct
    /// block, [`dense`]), the group keeps every link as a link message instead: its group info
    /// stores a maximum of compact links equal to their number (`H5Pset_link_phase_change`),
    /// a layout HDF5 writes for such a group creation property list.
    pub fn create_group_for(
        &mut self,
        parent: GroupId,
        name: &str,
        links: &[&[u8]],
    ) -> Result<GroupId> {
        let max_compact = if links.len() <= MAX_COMPACT || Dense::holds(links) {
            MAX_COMPACT
        } else if links.len() <= usize::from(u16::MAX) {
            links.len()
        } else {
            return Err(Error::Unsupported(
                "a group of more than 65535 links whose names do not fit a fractal heap block"
                    .into(),
            ));
        };
        let g = self.new_group(max_compact);
        self.link(parent, name, g)?;
        Ok(GroupId(g))
    }

    /// `H5Dcreate2` (`H5D__update_oh_info`): the dataset's header and messages, then its link.
    fn new_dataset(
        &mut self,
        parent: GroupId,
        name: &str,
        wtype: WType,
        n: u64,
        storage: Storage,
    ) -> Result<(usize, usize)> {
        let chunks = match storage {
            Storage::Contiguous => None,
            Storage::Chunked { chunk, level } => Some((vec![chunk as u32], level)),
        };
        self.new_array(parent, name, wtype, vec![n], chunks, None)
    }

    /// [`Writer::new_dataset`] of any number of dimensions (`dims`, the slowest first), in chunks of
    /// the given dimensions and deflate level or contiguous.
    fn new_array(
        &mut self,
        parent: GroupId,
        name: &str,
        wtype: WType,
        dims: Vec<u64>,
        chunks: Option<(Vec<u32>, u32)>,
        fill: Option<&[u8]>,
    ) -> Result<(usize, usize)> {
        let n: u64 = dims.iter().product();
        let mut oh = ObjHeader::create(&mut self.space, DATASET_HEADER, self.time);
        oh.append(&mut self.space, Native::Dataspace { dims }, 0);
        oh.append(&mut self.space, Native::Datatype(wtype), CONSTANT);
        let (alloc_time, fill_time) = match (wtype, &chunks) {
            // Variable-length data: the fill value is written on allocation.
            (WType::VlenString, _) => (2, 0),
            (_, None) => (2, 2),
            (_, Some(_)) => (3, 2),
        };
        let fill = match fill {
            None => Native::Fill {
                alloc_time,
                fill_time,
            },
            Some(value) => Native::FillWith {
                alloc_time,
                fill_time,
                value: value.to_vec(),
            },
        };
        oh.append(&mut self.space, fill, CONSTANT);
        let layout = match chunks {
            None => WLayout::Contiguous {
                addr: UNDEF,
                size: n * wtype.size() as u64,
            },
            Some((mut dims, level)) => {
                oh.append(&mut self.space, Native::Pline { level }, CONSTANT);
                dims.push(wtype.size() as u32);
                WLayout::Chunked { addr: UNDEF, dims }
            }
        };
        let li = oh.append(&mut self.space, Native::Layout(layout), 0);
        self.objs.push(Obj {
            oh,
            kind: Kind::Dataset,
        });
        let d = self.objs.len() - 1;
        self.link(parent, name, d)?;
        Ok((d, li))
    }

    /// A dataset of one variable-length string (`createDataSet` with `H5T_VARIABLE` `C_S1`
    /// and a dataspace of one element, then `write`).
    pub fn write_string(&mut self, parent: GroupId, name: &str, value: &[u8]) -> Result<()> {
        let (d, li) = self.new_dataset(parent, name, WType::VlenString, 1, Storage::Contiguous)?;
        let addr = self.space.alloc(Mem::Draw, 16);
        let id = self.gheap.insert(&mut self.space, value);
        let mut desc = Vec::with_capacity(16);
        desc.extend_from_slice(&(value.len() as u32).to_le_bytes());
        desc.extend_from_slice(&id.addr.to_le_bytes());
        desc.extend_from_slice(&id.index.to_le_bytes());
        self.put_raw(addr, desc);
        self.objs[d]
            .oh
            .rewrite(li, Native::Layout(WLayout::Contiguous { addr, size: 16 }));
        Ok(())
    }

    /// A one-dimensional floating-point dataset, written whole.
    pub fn write_floats(
        &mut self,
        parent: GroupId,
        name: &str,
        values: Floats<'_>,
        storage: Storage,
    ) -> Result<()> {
        let n = values.len();
        let wtype = values.wtype();
        if let Storage::Chunked { chunk, .. } = storage
            && (chunk == 0 || chunk > u64::from(u32::MAX))
        {
            return Err(Error::Write("all chunk dimensions must be positive".into()));
        }
        let (d, li) = self.new_dataset(parent, name, wtype, n as u64, storage)?;
        if n == 0 {
            return Ok(());
        }
        let esize = wtype.size();
        match storage {
            Storage::Contiguous => {
                let size = (n * esize) as u64;
                let addr = self.space.alloc(Mem::Draw, size);
                self.put_raw(addr, values.bytes(0, n));
                self.objs[d]
                    .oh
                    .rewrite(li, Native::Layout(WLayout::Contiguous { addr, size }));
            }
            Storage::Chunked { chunk, level } => {
                let chunk = chunk as usize;
                let dims = vec![chunk as u32, esize as u32];
                let tree = ChunkBTree::create(&mut self.space, dims.clone());
                let tree_addr = tree.root;
                self.btrees.push(tree);
                let t = self.btrees.len() - 1;
                self.objs[d].oh.rewrite(
                    li,
                    Native::Layout(WLayout::Chunked {
                        addr: tree_addr,
                        dims,
                    }),
                );
                let chunk_bytes = chunk * esize;
                let nchunks = n.div_ceil(chunk);
                let cached = chunk_bytes <= CHUNK_CACHE;
                let mut pending = Vec::new();
                for k in 0..nchunks {
                    let start = k * chunk;
                    let end = (start + chunk).min(n);
                    let mut data = values.bytes(start, end);
                    data.resize(chunk_bytes, 0);
                    if cached {
                        pending.push((k, data));
                    } else {
                        self.flush_chunk(t, k, &data, level);
                    }
                }
                // H5Dclose flushes the chunk cache.
                for (k, data) in pending {
                    self.flush_chunk(t, k, &data, level);
                }
            }
        }
        Ok(())
    }

    /// An array of `dims` elements (the slowest dimension first) written whole from its
    /// little-endian `bytes`: contiguous, or, with a deflate `level`, in chunks of one step of the
    /// slowest dimension (`H5Pset_chunk`, `H5Pset_deflate`, one `H5Dwrite`), as ITK's
    /// `HDF5ImageIO` writes an image.
    pub fn write_array(
        &mut self,
        parent: GroupId,
        name: &str,
        element: Element,
        dims: &[u64],
        bytes: &[u8],
        level: Option<u32>,
    ) -> Result<()> {
        let wtype = element.wtype();
        let n: u64 = dims.iter().product();
        if bytes.len() as u64 != n * wtype.size() as u64 {
            return Err(Error::Write(format!(
                "{name}: {} bytes for {n} elements",
                bytes.len()
            )));
        }
        let Some(level) = level else {
            let (d, li) = self.new_array(parent, name, wtype, dims.to_vec(), None, None)?;
            if n > 0 {
                let size = bytes.len() as u64;
                let addr = self.space.alloc(Mem::Draw, size);
                self.put_raw(addr, bytes.to_vec());
                self.objs[d]
                    .oh
                    .rewrite(li, Native::Layout(WLayout::Contiguous { addr, size }));
            }
            return Ok(());
        };
        let step = bytes.len() / (dims.first().copied().unwrap_or(1) as usize).max(1);
        if n == 0 || step as u64 > u64::from(u32::MAX) {
            return Err(Error::Write("chunk size must be > 0 and < 4GB".into()));
        }
        let mut chunk: Vec<u32> = dims.iter().map(|d| *d as u32).collect();
        chunk[0] = 1;
        let (d, li) = self.new_array(
            parent,
            name,
            wtype,
            dims.to_vec(),
            Some((chunk.clone(), level)),
            None,
        )?;
        chunk.push(wtype.size() as u32);
        let tree = ChunkBTree::create(&mut self.space, chunk.clone());
        let addr = tree.root;
        self.btrees.push(tree);
        let t = self.btrees.len() - 1;
        self.objs[d]
            .oh
            .rewrite(li, Native::Layout(WLayout::Chunked { addr, dims: chunk }));
        for (k, data) in bytes.chunks(step).enumerate() {
            let mut scaled = vec![0; dims.len() + 1];
            scaled[0] = k as u64;
            self.flush_chunk_at(t, scaled, data, level);
        }
        Ok(())
    }

    /// `H5Dcreate2` and `H5Dwrite`: a dataset of any shape, chunks and fill value.
    pub fn dataset(&mut self, parent: GroupId, name: &str, d: &Dataset<'_>) -> Result<ObjectId> {
        let wtype = d.element.wtype();
        let esize = wtype.size();
        let n: u64 = d.dims.iter().product();
        if d.data.is_some_and(|b| b.len() as u64 != n * esize as u64) {
            return Err(Error::Write(format!(
                "{name}: other bytes than {n} elements"
            )));
        }
        let chunks = match d.chunks {
            None => None,
            Some((c, level)) => {
                let small = c.iter().all(|&c| c > 0 && c <= u64::from(u32::MAX));
                if c.len() != d.dims.len() || c.is_empty() || !small {
                    return Err(Error::Write("all chunk dimensions must be positive".into()));
                }
                Some((c.iter().map(|&c| c as u32).collect::<Vec<_>>(), level))
            }
        };
        let (id, li) =
            self.new_array(parent, name, wtype, d.dims.to_vec(), chunks.clone(), d.fill)?;
        let Some(data) = d.data.filter(|b| !b.is_empty()) else {
            return Ok(ObjectId(id));
        };
        let Some((mut chunk, level)) = chunks else {
            let size = data.len() as u64;
            let addr = self.space.alloc(Mem::Draw, size);
            self.put_raw(addr, data.to_vec());
            self.objs[id]
                .oh
                .rewrite(li, Native::Layout(WLayout::Contiguous { addr, size }));
            return Ok(ObjectId(id));
        };
        let shape: Vec<usize> = d.dims.iter().map(|&n| n as usize).collect();
        let edge: Vec<usize> = chunk.iter().map(|&n| n as usize).collect();
        chunk.push(esize as u32);
        let tree = ChunkBTree::create(&mut self.space, chunk.clone());
        let addr = tree.root;
        self.btrees.push(tree);
        let t = self.btrees.len() - 1;
        self.objs[id]
            .oh
            .rewrite(li, Native::Layout(WLayout::Chunked { addr, dims: chunk }));
        let rank = shape.len();
        let zeros = vec![0; esize];
        let empty = d.fill.unwrap_or(&zeros);
        let cells: usize = edge.iter().product();
        let mut scaled = vec![0usize; rank];
        loop {
            let mut block = empty.repeat(cells);
            copy_block(data, &shape, &edge, &scaled, esize, &mut block);
            let mut place: Vec<u64> = scaled.iter().map(|&k| k as u64).collect();
            place.push(0);
            self.flush_chunk_at(t, place, &block, level);
            // The next chunk, the fastest dimension first.
            let Some(axis) = (0..rank)
                .rev()
                .find(|&a| (scaled[a] + 1) * edge[a] < shape[a])
            else {
                return Ok(ObjectId(id));
            };
            scaled[axis] += 1;
            scaled[axis + 1..].fill(0);
        }
    }

    /// `H5Acreate2` and `H5Awrite`: an attribute of an object, a message of its header.
    pub fn attribute(
        &mut self,
        object: impl Into<ObjectId>,
        name: &str,
        value: AttributeValue<'_>,
    ) -> Result<()> {
        let list = |n: usize| if n == 1 { Vec::new() } else { vec![n as u64] };
        let (dtype, dims, data) = match value {
            AttributeValue::Text(b) => (WType::FixedString(b.len() as u32), Vec::new(), b.to_vec()),
            AttributeValue::F64(v) => {
                let b = v.iter().flat_map(|x| x.to_le_bytes()).collect();
                (WType::F64, list(v.len()), b)
            }
            AttributeValue::F32(v) => {
                let b = v.iter().flat_map(|x| x.to_le_bytes()).collect();
                (WType::F32, list(v.len()), b)
            }
            AttributeValue::I32(v) => {
                let b = v.iter().flat_map(|x| x.to_le_bytes()).collect();
                let int = WType::Int {
                    size: 4,
                    signed: true,
                };
                (int, list(v.len()), b)
            }
        };
        let message = Native::Attribute {
            name: name.as_bytes().to_vec(),
            dtype,
            dims,
            data,
        };
        if dtype.size() == 0 {
            return Err(Error::Write(format!(
                "{name}: an attribute's string of size 0"
            )));
        }
        if message.raw_size() > usize::from(u16::MAX) {
            return Err(Error::Unsupported(format!(
                "{name}: an attribute of more than 65535 bytes"
            )));
        }
        let oh = &mut self.objs[object.into().0].oh;
        if !oh
            .mesgs
            .iter()
            .any(|m| matches!(m.native, Native::AttributeInfo))
        {
            oh.append(&mut self.space, Native::AttributeInfo, 0);
        }
        oh.append(&mut self.space, message, 0);
        Ok(())
    }

    /// `H5D__chunk_flush_entry`: filter, allocate, write and index one chunk. The deflate
    /// filter is optional (`H5Pset_deflate`): when the compressed chunk would not fit in the
    /// buffer `H5Z__filter_deflate` gives `compress2` (`ceil(1.001 n) + 12` bytes), the filter
    /// fails, and the chunk is stored as it is, its filter-mask bit set (`H5Z_pipeline`).
    fn flush_chunk(&mut self, tree: usize, k: usize, data: &[u8], level: u32) {
        self.flush_chunk_at(tree, vec![k as u64, 0], data, level);
    }

    fn flush_chunk_at(&mut self, tree: usize, scaled: Vec<u64>, data: &[u8], level: u32) {
        let compressed = (self.deflate)(data, level);
        let room = (data.len() as f64 * 1.001).ceil() as usize + 12;
        let (z, mask) = if compressed.len() > room {
            (data.to_vec(), 1)
        } else {
            (compressed, 0)
        };
        let addr = self.space.alloc(Mem::Draw, z.len() as u64);
        let rec = ChunkRecord {
            scaled,
            nbytes: z.len() as u32,
            mask,
            addr,
        };
        self.put_raw(addr, z);
        self.btrees[tree].insert(&mut self.space, &rec);
    }

    /// `H5Fclose`: releases the free space, then writes everything at its address. Returns
    /// the file's bytes.
    pub fn finish(self) -> Vec<u8> {
        let mut out = Vec::new();
        let run = self.emit(&mut |piece| {
            match piece {
                Piece::Size(n) => out = vec![0u8; n as usize],
                Piece::At(addr, bytes) => {
                    let a = addr as usize;
                    out[a..a + bytes.len()].copy_from_slice(bytes);
                }
            }
            Ok(())
        });
        run.expect("writing into memory");
        out
    }

    /// [`Writer::finish`] for a writer made by [`Writer::into_file`].
    pub fn finish_file(mut self) -> std::io::Result<()> {
        let (mut file, state) = self.file.take().expect("a writer into a file");
        state?;
        self.emit(&mut |piece| match piece {
            Piece::Size(n) => file.set_len(n),
            Piece::At(addr, bytes) => write_at(&mut file, addr, bytes),
        })
    }

    fn emit(
        mut self,
        put: &mut dyn FnMut(Piece<'_>) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        // H5F__flush_phase1 releases the aggregators; flushing the metadata cache then gives
        // real file space to what has a temporary address: the free-space section infos (as
        // their headers are flushed, in address order), then the heaps' direct blocks (at the
        // top of the temporary space, the last created first).
        self.space.free_aggrs();
        let mut order: Vec<usize> = (0..self.dense.len()).collect();
        order.sort_by_key(|&d| self.dense[d].fs_addr());
        for d in order {
            self.dense[d].place_sections(&mut self.space);
        }
        for d in (0..self.dense.len()).rev() {
            self.dense[d].place_block(&mut self.space);
        }
        self.space.close();
        let eoa = self.space.eoa;
        put(Piece::Size(eoa))?;
        for obj in &self.objs {
            for (addr, image) in obj.oh.serialize() {
                put(Piece::At(addr, &image))?;
            }
        }
        for c in &self.gheap.collections {
            put(Piece::At(c.addr, &c.image))?;
        }
        for t in &self.btrees {
            for (addr, image) in t.serialize() {
                put(Piece::At(addr, &image))?;
            }
        }
        for d in &self.dense {
            for (addr, image) in d.serialize() {
                put(Piece::At(addr, &image))?;
            }
        }
        for (addr, bytes) in std::mem::take(&mut self.raw) {
            put(Piece::At(addr, &bytes))?;
        }
        // Superblock version 2.
        let mut sb = Vec::with_capacity(SUPERBLOCK as usize);
        sb.extend_from_slice(&crate::superblock::SIGNATURE);
        sb.extend_from_slice(&[2, 8, 8, 0]);
        sb.extend_from_slice(&0u64.to_le_bytes());
        sb.extend_from_slice(&UNDEF.to_le_bytes());
        sb.extend_from_slice(&eoa.to_le_bytes());
        sb.extend_from_slice(&self.objs[0].oh.addr().to_le_bytes());
        let sum = crate::checksum::metadata(&sb);
        sb.extend_from_slice(&sum.to_le_bytes());
        put(Piece::At(0, &sb))
    }
}
