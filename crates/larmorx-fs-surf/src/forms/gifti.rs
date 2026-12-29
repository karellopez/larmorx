// SPDX-License-Identifier: Apache-2.0
//! A surface as a GIFTI file, read (`specs/freesurfer-surfio.md` §107) and written (§109.1 to §109.3), and a number per vertex
//! written as one (§109.2).

use std::sync::Arc;

use larmorx_core::cfmt::Streams;
use larmorx_core::cscan::{sscanf_f32, sscanf_i32};
use larmorx_core::defects::{
    Defect, FS_147, FS_381, FS_382, FS_383, FS_385, FS_386, FS_387, FS_389, FS_393, FS_395, FS_396,
    FS_397, FS_398, FS_521, Notices,
};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::mri::{ColorTable, ColorTableEntry, VolGeom};
use larmorx_fs_core::process::{DIAG_VERBOSE, Process, Stop, codes};
use larmorx_fs_core::sse;
use larmorx_fs_core::system::effective_user;
use larmorx_io::gifti::{
    CoordSystem, DataArray, Dialect, GIFTI_ENCODING_B64GZ, GIFTI_ENDIAN_LITTLE,
    GIFTI_IND_ORD_ROW_MAJOR, Gifti, GiftiImage, NIFTI_INTENT_NONE, NIFTI_INTENT_POINTSET,
    NIFTI_INTENT_TIME_SERIES, NIFTI_INTENT_TRIANGLE, NIFTI_TYPE_FLOAT32, NIFTI_TYPE_INT32, NvPairs,
    intent_to_string,
};

use crate::columns::Columns;
use crate::mesh::Mesh;
use crate::names::{opens, text};
use crate::surface::{Hemisphere, Ripped, Surface, Talairach, Values};
use crate::write::space_of;

pub mod parts;

const NORMAL: i32 = 11;
const LABEL: i32 = 1002;
const GENMATRIX: i32 = 1004;
const VECTOR: i32 = 1007;
const NODE_INDEX: i32 = 2002;
const RGB_VECTOR: i32 = 2003;
const RGBA_VECTOR: i32 = 2004;
const SHAPE: i32 = 2005;
/// The most command lines a surface keeps.
const COMMANDS: i32 = 1000;

/// A process's two streams as gifticlib's.
struct Out<'a>(&'a mut Process);

impl Streams for Out<'_> {
    fn out(&mut self, text: &str) {
        self.0.put_out(text.as_bytes());
    }
    fn err(&mut self, text: &str) {
        self.0.put_err(text.as_bytes());
    }
}

/// FreeSurfer's two changes to gifticlib (§107.1): any version that reads as the number 1, coordinate systems under a
/// time series too.
struct FreeSurfer;

impl Dialect for FreeSurfer {
    fn check_version(&self, gim: &GiftiImage, whine: bool, out: &mut dyn Streams) -> i32 {
        match &gim.version {
            None => 0,
            Some(v) if sscanf_f32(v) == Some(1.0) => 0,
            v => {
                if whine {
                    let read = v.as_ref().and_then(|v| sscanf_f32(v)).unwrap_or(0.0);
                    out.err(&format!(
                        "** invalid: gim version = {read:.6}, expected 1.000000\n"
                    ));
                }
                1
            }
        }
    }
    fn coordsys_intent_message(&self, da_index: i32, intent: i32) -> Option<String> {
        let ok = matches!(intent, NIFTI_INTENT_POINTSET | NIFTI_INTENT_TIME_SERIES);
        (!ok).then(|| {
            format!(
                "** DA[{da_index}] has coordsys with intent {} (should be NIFTI_INTENT_POINTSET or NIFTI_INTENT_TIME_SERIES)\n",
                intent_to_string(intent)
            )
        })
    }
}

/// A call of gifticlib with the process's streams and notices.
fn with<T>(p: &mut Process, f: impl FnOnce(&mut Out, &mut Notices) -> T) -> T {
    let mut notices = Notices::new(p.mode());
    let r = f(&mut Out(p), &mut notices);
    for n in notices.into_vec() {
        p.note(n.defect, n.detail);
    }
    r
}

/// The value of an entry of an array's metadata.
fn entry<'a>(m: &'a NvPairs, name: &[u8]) -> Option<&'a [u8]> {
    let at = m.name.iter().position(|n| n.as_deref() == Some(name))?;
    m.value[at].as_deref()
}

/// The reader on one file.
struct Reader<'a> {
    p: &'a mut Process,
    name: &'a [u8],
    /// A face has a vertex the surface does not have, which `reproduce` meets later as FreeSurfer does.
    outside: bool,
}

/// Nothing read, after a message.
type Read<T> = Result<Option<T>, Stop>;

impl Reader<'_> {
    /// `mrisReadGIFTIdanum: <before> <file><after>` on standard error.
    fn say(&mut self, before: &str, after: &str) {
        let t = text(&[
            b"mrisReadGIFTIdanum: ",
            before.as_bytes(),
            b" ",
            self.name,
            after.as_bytes(),
            b"\n",
        ]);
        self.p.put_err(&t);
    }

    fn no<T>(&mut self, before: &str, after: &str) -> Read<T> {
        self.say(before, after);
        Ok(None)
    }

    /// A defect that ends FreeSurfer in a crash; by default its message and nothing read.
    fn crash<T>(&mut self, d: &'static Defect, before: &str, after: &str) -> Read<T> {
        if self.p.mode().reproduce() {
            self.p.note(d, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        self.p.note(d, "refused (FreeSurfer crashes)");
        self.no(before, after)
    }

    /// An array's rows and columns, as the reader takes them.
    fn extents(&mut self, g: &Gifti, da: &DataArray) -> (i64, i64) {
        let (rows, cols, _) = with(self.p, |out, _| g.da_rows_cols(da, out));
        if da.ind_ord == GIFTI_IND_ORD_ROW_MAJOR {
            (rows, cols)
        } else {
            (cols, rows)
        }
    }

    fn value(&mut self, da: &DataArray, row: usize, col: usize) -> Result<f64, Stop> {
        self.p
            .gifti_get_da_value_2d(Some(da), row as i32, col as i32)
    }

    fn values(&mut self, da: &DataArray, rows: usize, cols: usize) -> Result<Vec<f32>, Stop> {
        let little = da.datatype == NIFTI_TYPE_FLOAT32
            && da.ind_ord == GIFTI_IND_ORD_ROW_MAJOR
            && da.data.as_ref().is_some_and(|d| d.len() == 4 * rows * cols)
            && (cols == 1 || da.num_dim == 2);
        if little {
            let d = da.data.as_deref().unwrap_or_default();
            let words = d.as_chunks::<4>().0;
            let quiet = |b: &[u8; 4]| sse::narrow(sse::widen(f32::from_le_bytes(*b)));
            return Ok(words.iter().map(quiet).collect());
        }
        let mut v = Vec::with_capacity(rows * cols);
        for r in 0..rows {
            for c in 0..cols {
                v.push(sse::narrow(self.value(da, r, c)?));
            }
        }
        Ok(v)
    }

    fn integer(&mut self, da: &DataArray, row: usize, col: usize) -> Result<i32, Stop> {
        let v = self.value(da, row, col)?;
        Ok(self.p.to_int(v))
    }
}

/// `mrisReadGIFTIdanum(name)` into a new surface (§107).
pub(crate) fn read(p: &mut Process, name: &[u8]) -> Result<Option<Surface>, Stop> {
    Ok(match read_beside(p, name, None)? {
        Some(Beside::New(s)) => Some(*s),
        _ => None,
    })
}

/// The numbers of a file's vertices into those of a surface that is there; false after a message. A file with a surface of its own keeps
/// them for that one, which nobody sees.
pub(crate) fn read_values(p: &mut Process, name: &[u8], to: &mut Values) -> Result<bool, Stop> {
    Ok(read_beside(p, name, Some(to))?.is_some())
}

/// What a file gave: a surface, or numbers for the one that was there.
enum Beside {
    New(Box<Surface>),
    Given,
}

fn read_beside(
    p: &mut Process,
    name: &[u8],
    given: Option<&mut Values>,
) -> Result<Option<Beside>, Stop> {
    let mut g = Gifti::new();
    let path = path_of(name);
    let there = opens(p, name);
    let image = if there {
        with(p, |out, notices| {
            g.read_image(&path, true, &FreeSurfer, out, notices)
        })
    } else {
        p.put_err(&text(&[
            b"** failed to open GIFTI XML file '",
            name,
            b"'\n",
        ]));
        None
    };
    let mut r = Reader {
        p,
        name,
        outside: false,
    };
    let Some(mut image) = image else {
        return r.no("ERROR reading gifti", "");
    };
    match image.version.as_deref() {
        Some(b"1") => image.version = Some(b"1.0".to_vec()),
        None => {
            if r.p.mode().reproduce() {
                r.p.note(&FS_395, "FreeSurfer's crash on a file without a version");
                return Err(Stop::Exit(139));
            }
            r.p.note(
                &FS_395,
                "a file without a version read (FreeSurfer crashes)",
            );
        }
        _ => {}
    }
    let fix = r.p.mode().fix();
    let valid = with(r.p, |out, notices| {
        g.valid_gifti_image(Some(&image), true, &FreeSurfer, fix, out, notices)
    });
    if !valid {
        return r.no("GIFTI file", " is invalid!");
    }
    let table = if image.labeltable.is_empty() {
        None
    } else {
        match r.label_table(&g, &image)? {
            Some(t) => Some(t),
            None => return Ok(None),
        }
    };
    let arrays: Vec<&DataArray> = image.darray.iter().flatten().collect();
    let last = |i: i32| arrays.iter().rev().copied().find(|d| d.intent == i);
    let mut new = None;
    let mut fresh = Values::default();
    let values = match (
        last(NIFTI_INTENT_POINTSET),
        last(NIFTI_INTENT_TRIANGLE),
        given,
    ) {
        (Some(coordinates), Some(faces), _) => {
            let Some(s) = r.surface(&g, coordinates, faces)? else {
                return Ok(None);
            };
            fresh = Values::none(s.mesh.vertices());
            new = Some(Box::new(s));
            &mut fresh
        }
        (_, _, Some(values)) => values,
        _ => return r.no("mris is NULL! found when parsing file", ""),
    };
    if table.is_some() || new.is_some() {
        values.table = table;
    }
    if let Some(t) = &values.table {
        let entries = t.entries.iter().flatten().count();
        let labels = image.labeltable.len();
        if entries != labels {
            let t = format!(
                "mrisReadGIFTIdanum: ct_entries:{entries} != labeltable_entries:{labels}\n"
            );
            r.p.put_err(t.as_bytes());
            return Ok(None);
        }
    }
    if r.arrays(&g, &image, &arrays, values)?.is_none() {
        return Ok(None);
    }
    if r.outside {
        r.p.note(&FS_383, "FreeSurfer's crash on a face outside the surface");
        return Err(Stop::Exit(139));
    }
    Ok(Some(match new {
        Some(mut s) => {
            s.values = Some(Box::new(fresh));
            Beside::New(s)
        }
        None => Beside::Given,
    }))
}

impl Reader<'_> {
    /// §107.2: the vertices, the faces and what the coordinates' metadata say.
    fn surface(&mut self, g: &Gifti, xyz: &DataArray, tri: &DataArray) -> Read<Surface> {
        let (n, c) = self.extents(g, xyz);
        if n < 1 || c != 3 {
            let after = format!(": num_vertices={} num_cols={}", n as i32, c as i32);
            return self.no("malformed coords data array in file", &after);
        }
        let (m, c) = self.extents(g, tri);
        if m < 1 || c != 3 {
            let after = format!(": num_faces={} num_cols={}", m as i32, c as i32);
            return self.no("malformed faces data array in file", &after);
        }
        let (n, m) = (n as usize, m as usize);
        let at = self.values(xyz, n, 3)?;
        let mut faces = vec![[0u32; 3]; m];
        let mut count = vec![0u32; n];
        for (f, t) in faces.iter_mut().enumerate() {
            for (k, to) in t.iter_mut().enumerate() {
                let v = self.integer(tri, f, k)?;
                let Some(seen) = usize::try_from(v).ok().and_then(|v| count.get_mut(v)) else {
                    if self.p.mode().reproduce() {
                        // (FreeSurfer counts it in memory outside the surface and goes on to the other arrays)
                        self.outside = true;
                        continue;
                    }
                    self.p.note(&FS_383, "a face outside the surface refused (FreeSurfer counts it in memory outside the surface)");
                    let t =
                        format!("face {f} vertex {k}: {v} is not a vertex of the surface in file");
                    return self.no(&t, "");
                };
                *seen += 1;
                if *seen == 256 {
                    if self.p.mode().reproduce() {
                        self.p.note(&FS_147, "a vertex of more than 255 faces: every face kept in its list (FreeSurfer counts them modulo 256)");
                    } else {
                        self.p.note(&FS_147, "a surface with a vertex of more than 255 faces refused (FreeSurfer counts them modulo 256)");
                        return self
                            .no(&format!("vertex {v} is in more than 255 faces in file"), "");
                    }
                }
                *to = v as u32;
            }
        }
        let position = Columns::from_triples(at.as_chunks::<3>().0.iter().copied());
        let mut s = Surface::new(Arc::new(Mesh::new(n, faces)), position);
        s.name = self.name.to_vec();
        let meta = &xyz.meta;
        s.hemisphere = match entry(meta, b"AnatomicalStructurePrimary") {
            Some(b"CortexRight") => Hemisphere::Right,
            Some(b"CortexLeft") => Hemisphere::Left,
            _ => Hemisphere::Neither,
        };
        self.geometry(meta, &mut s.geometry);
        if let Some(a) = entry(meta, b"TAG_GROUP_AVG_SURFACE_AREA").and_then(sscanf_f32) {
            s.group_area = a;
        }
        let k = entry(meta, b"NUM_TAG_CMDLINE")
            .and_then(sscanf_i32)
            .unwrap_or(0);
        let mut first = 0;
        if k > COMMANDS {
            self.p.put_out(format!("[WARN] mrisReadGIFTIdanum():  too many commands ({k}) in file. Only last {COMMANDS} will be saved!\n").as_bytes());
            self.p.note(
                &FS_382,
                "the last 1,000 command lines read (FreeSurfer never returns)",
            );
            first = k - COMMANDS;
        }
        for k in first..k {
            let Some(c) = entry(meta, format!("TAG_CMDLINE#{k}").as_bytes()) else {
                self.p.put_out(
                    format!(
                        "[ERROR] TAG_CMDLINE out of sync! No value found for TAG_CMDLINE#{k}\n"
                    )
                    .as_bytes(),
                );
                break;
            };
            s.commands.push(c.to_vec());
        }
        for c in xyz.coordsys.iter().flatten() {
            match (c.dataspace.as_deref(), c.xformspace.as_deref()) {
                (Some(b"NIFTI_XFORM_SCANNER_ANAT"), _) => s.real_ras = 1,
                (None, _) | (Some(b"NIFTI_XFORM_UNKNOWN"), None) => {
                    if self.p.mode().reproduce() {
                        self.p.note(
                            &FS_387,
                            "FreeSurfer's crash on a coordinate system without its spaces",
                        );
                        return Err(Stop::Exit(139));
                    }
                    self.p.note(
                        &FS_387,
                        "a coordinate system without its spaces passed over (FreeSurfer crashes)",
                    );
                }
                (Some(b"NIFTI_XFORM_UNKNOWN"), Some(b"NIFTI_XFORM_TALAIRACH")) => {
                    let mut m = larmorx_fs_core::maths::matrix::Matrix::zeros(
                        4,
                        4,
                        larmorx_fs_core::maths::matrix::MATRIX_REAL,
                    );
                    for (i, v) in c.xform.as_flattened().iter().enumerate() {
                        m.set(i as i32 / 4 + 1, i as i32 % 4 + 1, *v as f32);
                    }
                    s.talairach = Some(Talairach {
                        transform: self.p.lta_alloc(1, None)?,
                        to: Some(m),
                        from: None,
                    });
                }
                _ => {}
            }
        }
        Ok(Some(s))
    }

    /// The volume's geometry: valid when all its nineteen entries are there.
    fn geometry(&mut self, m: &NvPairs, g: &mut VolGeom) {
        let mut there = 0;
        let ints = [
            (&b"VolGeomWidth"[..], &mut g.width),
            (b"VolGeomHeight", &mut g.height),
            (b"VolGeomDepth", &mut g.depth),
        ];
        for (name, to) in ints {
            if let Some(v) = entry(m, name).and_then(sscanf_i32) {
                *to = v;
                there += 1;
            }
        }
        for (name, to) in GEOMETRY.iter().zip(floats(g)) {
            if let Some(v) = entry(m, format!("VolGeom{name}").as_bytes()).and_then(sscanf_f32) {
                *to = v;
                there += 1;
            }
        }
        if let Some(v) = entry(m, b"VolGeomFname") {
            if v.len() >= 1024 {
                self.p
                    .note(&FS_381, "a volume's name of 1,024 bytes or more cut");
            }
            g.fname = v[..v.len().min(1024)].to_vec();
            there += 1;
        }
        if there == 19 {
            g.valid = 1;
        }
    }

    /// §107.3: the file's labels as a colour table.
    fn label_table(&mut self, g: &Gifti, image: &GiftiImage) -> Read<ColorTable> {
        let t = &image.labeltable;
        let who = text(&[b"readLabelTable(", self.name, b"): "]);
        let valid = with(self.p, |out, notices| {
            g.valid_label_table(t, true, out, notices)
        });
        if !valid {
            self.p
                .put_err(&text(&[&who, b"invalid labeltable found\n"]));
            return Ok(None);
        }
        let places = t.key.iter().copied().max().unwrap_or(-1).max(-1) + 1;
        let show = self.p.gdiag & DIAG_VERBOSE != 0;
        let mut colours: Vec<[f32; 4]> = Vec::new();
        if let Some(c) = &t.rgba {
            let given = c.as_chunks::<4>().0.iter();
            colours.extend(given.map(|c| c.map(|v| v.unwrap_or(0.0))));
        } else {
            self.p.set_random_seed(12);
            for _ in 0..t.len() {
                let mut c = [1f32; 4];
                for v in &mut c[..3] {
                    *v = self.p.random_number(0.0, 1.0)? as f32;
                }
                colours.push(c);
            }
        }
        if show {
            self.p.put_out(&text(&[
                b"[DEBUG] ",
                &who,
                format!("ct->nentries={places}, num_entries_to_read={}\n", t.len()).as_bytes(),
            ]));
        }
        let cut = |b: &[u8]| b[..b.len().min(1023)].to_vec();
        let mut table = ColorTable {
            entries: vec![None; places as usize],
            fname: cut(self.name),
            version: 2,
            ..ColorTable::default()
        };
        let mut used = 0;
        for (k, label) in t.key.iter().zip(&t.label) {
            let Ok(place) = usize::try_from(*k) else {
                if self.p.mode().reproduce() {
                    self.p
                        .note(&FS_389, "FreeSurfer's crash on a negative label key");
                    return Err(Stop::Exit(139));
                }
                self.p.note(
                    &FS_389,
                    "a negative label key refused (FreeSurfer writes before the table)",
                );
                self.p.put_err(&text(&[
                    &who,
                    format!("label key {k} is negative\n").as_bytes(),
                ]));
                return Ok(None);
            };
            let name = label.as_deref().unwrap_or_default();
            if let Some(had) = &table.entries[place] {
                let t = text(&[
                    &who,
                    format!("Duplicate labelkey {k}:").as_bytes(),
                    name,
                    b", was ",
                    &had.name,
                    b"\n",
                ]);
                self.p.put_out(&t);
                continue;
            }
            if show {
                self.p.put_out(&text(&[
                    b"[DEBUG] ",
                    &who,
                    format!("created ct->entries[{k}]\n").as_bytes(),
                ]));
            }
            let c = colours.get(used).copied().unwrap_or_default();
            used += 1;
            table.entries[place] = Some(ColorTableEntry {
                name: cut(name),
                rgbai: c.map(|c| self.level(c)),
                rgbaf: c,
                ..ColorTableEntry::default()
            });
        }
        self.p.ctab_find_duplicate_names(&table);
        Ok(Some(table))
    }

    /// A colour's part from 0 to 255.
    fn level(&mut self, c: f32) -> i32 {
        self.p.to_int((f64::from(c) * 256.0).floor()).min(255)
    }

    /// §107.4: the arrays of a number, a label or a colour per vertex.
    fn arrays(
        &mut self,
        g: &Gifti,
        image: &GiftiImage,
        arrays: &[&DataArray],
        to: &mut Values,
    ) -> Read<()> {
        let nv = to.curvature.len();
        let mut index: Option<Vec<usize>> = None;
        let (mut shapes, mut statistics) = (false, false);
        for (k, da) in arrays.iter().copied().enumerate() {
            if matches!(da.intent, NIFTI_INTENT_POINTSET | NIFTI_INTENT_TRIANGLE) {
                continue;
            }
            let (rows, cols) = self.extents(g, da);
            if da.intent == NODE_INDEX {
                if k > 0 {
                    return self.no(
                        "NODE_INDEX data array found but its not the first data array in file",
                        "",
                    );
                }
                if rows < 1 || rows > nv as i64 || cols > 1 {
                    let after = format!(
                        ": num_index_nodes={rows} num_cols={cols} max nvertices={nv}, num_cols>1"
                    );
                    return self.no("malformed NODE_INDEX data array in file", &after);
                }
                let mut l = Vec::new();
                for r in 0..rows as usize {
                    l.push(self.integer(da, r, 0)? as usize);
                }
                index = Some(l);
                continue;
            }
            let most = match da.intent {
                VECTOR | RGB_VECTOR => 3,
                RGBA_VECTOR => 4,
                GENMATRIX => 9,
                _ => 1,
            };
            if rows < 1 || rows != nv as i64 || cols > most {
                let after = format!(
                    ": num_vertices={} num_cols={} expected nvertices={nv}, num_cols={most}",
                    rows as i32, cols as i32
                );
                return self.no(&format!("malformed data array [{k}] in file"), &after);
            }
            let vertex = |r: usize| index.as_ref().map_or(r, |l| l[r]);
            match da.intent {
                SHAPE => {
                    if shapes {
                        self.again("shape", k);
                        continue;
                    }
                    shapes = true;
                    for (r, v) in self.values(da, nv, 1)?.into_iter().enumerate() {
                        if let Some(c) = to.curvature.get_mut(vertex(r)) {
                            *c = v;
                        }
                    }
                }
                LABEL => {
                    self.p.put_out(
                        format!("parsing dataarray #{k} (NIFTI_INTENT_LABEL) ...\n").as_bytes(),
                    );
                    let Some(table) = &to.table else {
                        self.p.put_err(b"mrisReadGIFTIdanum: NULL colortable\n");
                        return Ok(None);
                    };
                    let table = table.clone();
                    if da.data.is_none() {
                        return self.crash(
                            &FS_396,
                            &format!("label data array [{k}] has no data in file"),
                            "",
                        );
                    }
                    for r in 0..index.as_ref().map_or(nv, Vec::len) {
                        let key = self.key(da, r)?;
                        let a = self.annotation(&table, &image.labeltable.key, key);
                        if let Some(to) = to.annotation.get_mut(vertex(r)) {
                            *to = a;
                        }
                    }
                }
                VECTOR => {}
                RGB_VECTOR | RGBA_VECTOR => self.colours(da, to)?,
                GENMATRIX => {
                    let t = text(&[
                        b"WARNING: ignoring unsupported data array NIFTI_INTENT_GENMATRIX in file ",
                        self.name,
                        b"\n",
                    ]);
                    self.p.put_err(&t);
                }
                _ => {
                    if statistics {
                        self.again("stat/val", k);
                        continue;
                    }
                    statistics = true;
                    for (r, v) in self.values(da, nv, 1)?.into_iter().enumerate() {
                        if let Some(c) = to.value.get_mut(vertex(r)) {
                            *c = v;
                        }
                    }
                }
            }
        }
        Ok(Some(()))
    }

    /// A second array of a kind only the first of which is read.
    fn again(&mut self, what: &str, k: usize) {
        let t = text(&[
            format!("WARNING: a prior data array of {what} data has already been read!  Skipping data in array #{k} in file ").as_bytes(),
            self.name,
            b"\n",
        ]);
        self.p.put_err(&t);
    }

    /// A label array's key.
    fn key(&mut self, da: &DataArray, row: usize) -> Result<i32, Stop> {
        if da.datatype == NIFTI_TYPE_INT32 {
            return self.integer(da, row, 0);
        }
        if self.p.mode().fix() {
            self.p.note(
                &FS_385,
                "labels read by their type (FreeSurfer reads their bytes as 32-bit integers)",
            );
            return self.integer(da, row, 0);
        }
        self.p.note(
            &FS_385,
            "labels' bytes read as 32-bit integers, as in FreeSurfer",
        );
        let d = da.data.as_deref().unwrap_or_default();
        let word: [u8; 4] = std::array::from_fn(|i| d.get(4 * row + i).copied().unwrap_or(0));
        Ok(i32::from_le_bytes(word))
    }

    fn annotation(&mut self, t: &ColorTable, keys: &[i32], key: i32) -> i32 {
        if !keys.contains(&key) {
            return 0;
        }
        let place = usize::try_from(key)
            .ok()
            .and_then(|k| t.entries.get(k)?.as_ref());
        let Some(e) = place else {
            self.p.note(
                &FS_386,
                "a label without a place in the colour table: annotation 0",
            );
            return 0;
        };
        let [r, g, b, _] = e.rgbai;
        if self.p.gdiag & DIAG_VERBOSE != 0 {
            // (the vertex's own line; nothing recon-all runs asks for it)
            self.p.put_out(&text(&[
                format!("mrisReadGIFTIdanum(): tkey: {key}, name: ").as_bytes(),
                &e.name,
                b"\n",
            ]));
        }
        (b << 16).wrapping_add(g << 8).wrapping_add(r)
    }

    /// Colours per vertex, and the table of the colours there are (§107.5).
    fn colours(&mut self, da: &DataArray, to: &mut Values) -> Result<(), Stop> {
        let mut first = std::collections::BTreeMap::new();
        for v in 0..to.annotation.len() {
            let mut c = [0f32; 4];
            for (k, c) in c[..3].iter_mut().enumerate() {
                *c = sse::narrow(self.value(da, v, k)?);
            }
            let whole = [c[0], c[1], c[2]].map(|c| {
                if c > 1.0 {
                    self.p.to_int(f64::from(c))
                } else {
                    self.level(c)
                }
            });
            let a = whole[0] & 255 | (whole[1] & 255) << 8 | (whole[2] & 255) << 16;
            to.annotation[v] = a;
            first.entry(a).or_insert(c);
        }
        self.p.note(
            &FS_393,
            "the colours' fourth part kept as 0 (memory contents in FreeSurfer)",
        );
        let mut table = ColorTable {
            fname: self.name[..self.name.len().min(1023)].to_vec(),
            version: 2,
            ..ColorTable::default()
        };
        for (k, (a, c)) in first.into_iter().enumerate() {
            let rgbai = c.map(|c| self.level(c));
            let name = format!("Unknown_Label_{k}");
            let [r, g, b, alpha] = rgbai;
            self.p
                .put_out(format!("{k} {name} {a} ({r} {g} {b} {alpha})\n").as_bytes());
            table.entries.push(Some(ColorTableEntry {
                name: name.into_bytes(),
                rgbai,
                rgbaf: c,
                ..ColorTableEntry::default()
            }));
        }
        self.p.ctab_find_duplicate_names(&table);
        to.table = Some(table);
        Ok(())
    }
}

/// The geometry's fifteen numbers, in the metadata's names and order.
const GEOMETRY: [&str; 15] = [
    "Xsize", "Ysize", "Zsize", "X_R", "X_A", "X_S", "Y_R", "Y_A", "Y_S", "Z_R", "Z_A", "Z_S",
    "C_R", "C_A", "C_S",
];

fn floats(g: &mut VolGeom) -> impl Iterator<Item = &mut f32> {
    [&mut g.xsize, &mut g.ysize, &mut g.zsize]
        .into_iter()
        .chain(&mut g.x)
        .chain(&mut g.y)
        .chain(&mut g.z)
        .chain(&mut g.c)
}

/// A new array of `rows` x `cols` (one dimension for one column).
fn array(intent: i32, datatype: i32, rows: usize, cols: usize, data: Vec<u8>) -> DataArray {
    let mut dims = [0; 6];
    dims[0] = rows as i32;
    if cols > 1 {
        dims[1] = cols as i32;
    }
    DataArray {
        intent,
        datatype,
        ind_ord: GIFTI_IND_ORD_ROW_MAJOR,
        num_dim: if cols > 1 { 2 } else { 1 },
        dims,
        encoding: GIFTI_ENCODING_B64GZ,
        endian: GIFTI_ENDIAN_LITTLE,
        data: Some(data),
        nvals: (rows * cols) as i64,
        nbyper: 4,
        ..DataArray::default()
    }
}

fn add(m: &mut NvPairs, name: &str, value: &[u8]) {
    m.name.push(Some(name.as_bytes().to_vec()));
    m.value.push(Some(larmorx_io::gifti::cstr(value)));
}

/// The last of `list` whose text the name holds.
fn named<'a>(name: &[u8], list: &[(&str, &'a str)]) -> Option<&'a str> {
    let has = |w: &str| name.windows(w.len()).any(|t| t == w.as_bytes());
    list.iter().rev().find(|(w, _)| has(w)).map(|(_, v)| *v)
}

/// A new image with what every file says (§109.1).
fn image(p: &mut Process) -> GiftiImage {
    let mut g = GiftiImage {
        version: Some(b"1.0".to_vec()),
        ..GiftiImage::default()
    };
    if let Some(user) = effective_user() {
        add(&mut g.meta, "UserName", &user);
    }
    let date = p.current_date_time(true);
    add(&mut g.meta, "Date", &date);
    g
}

/// The image checked and written.
fn save(p: &mut Process, mut image: GiftiImage, name: &[u8]) -> i32 {
    let mut g = Gifti::new();
    let fix = p.mode().fix();
    let fail = |p: &mut Process, what: &[&[u8]]| {
        p.put_err(&text(&[b"MRISwriteGIFTI: ", &text(what), b"\n"]));
        codes::BAD_FILE
    };
    let valid = with(p, |out, notices| {
        g.valid_gifti_image(Some(&image), true, &FreeSurfer, fix, out, notices)
    });
    if !valid {
        return fail(p, &[b"GIFTI file ", name, b" is invalid!"]);
    }
    let path = path_of(name);
    let failed = with(p, |out, notices| {
        g.write_image(&mut image, &path, true, out, notices)
    });
    if failed != 0 {
        return fail(p, &[b"couldn't write image"]);
    }
    0
}

/// `MRISwriteGIFTI(surface, NIFTI_INTENT_POINTSET, name)` (§109.3).
pub(crate) fn write_surface(p: &mut Process, s: &Surface, name: &[u8]) -> Result<i32, Stop> {
    let mut g = image(p);
    let nv = s.position.len();
    let quiet = |v: f32| sse::narrow(sse::widen(v)).to_le_bytes();
    let bytes = s.position.triples().flatten().flat_map(quiet).collect();
    let mut xyz = array(NIFTI_INTENT_POINTSET, NIFTI_TYPE_FLOAT32, nv, 3, bytes);
    let faces = s.mesh.faces();
    let bytes = faces
        .as_flattened()
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let mut tri = array(
        NIFTI_INTENT_TRIANGLE,
        NIFTI_TYPE_INT32,
        faces.len(),
        3,
        bytes,
    );

    let mut other = None;
    let s = if s.real_ras == 0 && s.geometry.valid == 0 {
        // (the transform is looked for beside the file to be written)
        let mut t = s.clone();
        t.name = name.to_vec();
        crate::talairach::read(p, &mut t)?;
        t.name.clone_from(&s.name);
        &*other.insert(t)
    } else {
        s
    };
    if let Some((from, to, m)) = space_of(p, s)? {
        let xform = std::array::from_fn(|r| {
            std::array::from_fn(|c| f64::from(m.at(r as i32 + 1, c as i32 + 1)))
        });
        xyz.coordsys.push(Some(CoordSystem {
            dataspace: Some(from.to_vec()),
            xformspace: Some(to.to_vec()),
            xform,
        }));
    }
    let m = &mut xyz.meta;
    if !s.name.is_empty() {
        let name = &s.name[..];
        let lists: [(&str, &[(&str, &str)]); 3] = [
            (
                "AnatomicalStructurePrimary",
                &[("lh.", "CortexLeft"), ("rh.", "CortexRight")],
            ),
            (
                "AnatomicalStructureSecondary",
                &[
                    (".orig", "GrayWhite"),
                    (".smoothwm", "GrayWhite"),
                    (".white", "GrayWhite"),
                    (".graymid", "MidThickness"),
                    (".gray", "Pial"),
                    (".pial", "Pial"),
                ],
            ),
            (
                "GeometricType",
                &[
                    (".orig", "Reconstruction"),
                    (".smoothwm", "Reconstruction"),
                    (".white", "Anatomical"),
                    (".gray", "Anatomical"),
                    (".graymid", "Anatomical"),
                    (".pial", "Anatomical"),
                    (".inflated", "Inflated"),
                    (".sphere", "Spherical"),
                    (".qsphere", "Spherical"),
                    ("pial-outer", "Hull"),
                ],
            ),
        ];
        for (what, list) in lists {
            if let Some(v) = named(name, list) {
                add(m, what, v.as_bytes());
            }
        }
        let cut = s.ripped.as_ref().is_some_and(Ripped::cuts);
        let closed = if cut { "Cut" } else { "Closed" };
        add(&mut tri.meta, "TopologicalType", closed.as_bytes());
        add(m, "Name", name);
        add(&mut tri.meta, "Name", name);
    }
    if s.geometry.valid != 0 {
        let mut v = s.geometry.clone();
        add(m, "VolGeomFname", &v.fname);
        for (what, n) in [("Width", v.width), ("Height", v.height), ("Depth", v.depth)] {
            add(m, &format!("VolGeom{what}"), n.to_string().as_bytes());
        }
        for (what, x) in GEOMETRY.iter().zip(floats(&mut v)) {
            add(
                m,
                &format!("VolGeom{what}"),
                &sprintf_f64(b"%f", sse::widen(*x)),
            );
        }
        for (what, x) in ["X", "Y", "Z"].iter().zip(s.centre) {
            add(
                m,
                &format!("SurfaceCenter{what}"),
                &sprintf_f64(b"%f", sse::widen(x)),
            );
        }
    }
    if !matches!(s.group_area.abs(), a if a < f32::EPSILON) {
        let v = sprintf_f64(b"%.20f", sse::widen(s.group_area));
        add(m, "TAG_GROUP_AVG_SURFACE_AREA", &v);
    }
    if !s.commands.is_empty() {
        add(
            m,
            "NUM_TAG_CMDLINE",
            s.commands.len().to_string().as_bytes(),
        );
        for (k, c) in s.commands.iter().enumerate() {
            add(m, &format!("TAG_CMDLINE#{k}"), &c[..c.len().min(1023)]);
        }
    }
    g.darray = vec![Some(xyz), Some(tri)];
    g.num_da = 2;
    Ok(save(p, g, name))
}

/// `MRISwriteGIFTI(surface, NIFTI_INTENT_SHAPE, name, values' name)` (§109.2): a number per vertex.
pub(crate) fn write_shape(p: &mut Process, v: &[f32], name: &[u8], called: Option<&[u8]>) -> i32 {
    let mut g = image(p);
    let bytes = v.iter().flat_map(|v| v.to_le_bytes()).collect();
    let mut da = array(SHAPE, NIFTI_TYPE_FLOAT32, v.len(), 1, bytes);
    if let Some(n) = called {
        add(&mut da.meta, "Name", n);
        let kind = named(
            n,
            &[
                (".thickness", "Thickness"),
                (".curv", "CurvatureRadial"),
                (".sulc", "SulcalDepth"),
                (".area", "Area"),
                (".volume", "Volume"),
                (".jacobian", "Jacobian"),
            ],
        );
        if let Some(kind) = kind {
            add(&mut da.meta, "ShapeDataType", kind.as_bytes());
        }
    }
    g.darray = vec![Some(da)];
    g.num_da = 1;
    save(p, g, name)
}

/// The frames of a GIFTI file read as a volume of one row (§110.1).
pub(crate) struct Frames {
    pub vertices: i32,
    pub values: Vec<Vec<f32>>,
}

/// `MRISreadGiftiAsMRI(name)`: the arrays of the first kind of overlay the file has; nothing after a message.
pub(crate) fn as_volume(p: &mut Process, name: &[u8]) -> Result<Option<Frames>, Stop> {
    const KINDS: [i32; 5] = [
        NIFTI_INTENT_TIME_SERIES,
        SHAPE,
        NIFTI_INTENT_NONE,
        NORMAL,
        LABEL,
    ];
    let say = |p: &mut Process, before: &str, after: &str| {
        let (before, after) = (before.as_bytes(), after.as_bytes());
        p.put_err(&text(&[
            b"MRISreadGiftiAsMRI: ",
            before,
            name,
            after,
            b"\n",
        ]));
        Ok(None)
    };
    let mut g = Gifti::new();
    let path = path_of(name);
    let image = if opens(p, name) {
        with(p, |out, notices| {
            g.read_image(&path, true, &FreeSurfer, out, notices)
        })
    } else {
        let t = text(&[b"** failed to open GIFTI XML file '", name, b"'\n"]);
        p.put_err(&t);
        None
    };
    let Some(mut image) = image else {
        p.put_err(b"MRISreadGiftiAsMRI: gifti_read_image() returned NULL\n");
        return Ok(None);
    };
    if image.version.is_none() {
        if p.mode().reproduce() {
            p.note(&FS_395, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        p.note(&FS_395, "read all the same (FreeSurfer crashes)");
    }
    if image.version.as_deref() == Some(b"1") {
        image.version = Some(b"1.0".to_vec());
    }
    let fix = p.mode().fix();
    let valid = with(p, |out, notices| {
        g.valid_gifti_image(Some(&image), true, &FreeSurfer, fix, out, notices)
    });
    if !valid {
        return say(p, "GIFTI file ", " is invalid!");
    }
    let arrays: Vec<&DataArray> = image.darray.iter().flatten().collect();
    let known = |a: &DataArray| KINDS.contains(&a.intent);
    let Some(kind) = (KINDS.iter()).find(|&&k| arrays.iter().any(|a| a.intent == k)) else {
        return say(p, "no overlay data found in file ", "");
    };
    let mut kind = *kind;
    // (an array of no overlay's kind, the coordinates' or the vertices' numbers, counts here too)
    let mixed = arrays.iter().any(|a| a.intent != kind);
    let lost = mixed && p.mode().reproduce();
    if mixed {
        let what = if lost {
            "a frame for the arrays of every kind, only those of no kind read, as FreeSurfer's usually are"
        } else {
            "the arrays of the first kind of overlay (FreeSurfer reads a kind from memory it never wrote)"
        };
        p.note(&FS_521, what);
    }
    let taken: Vec<&DataArray> = (arrays.into_iter())
        .filter(|a| a.intent == kind || lost && known(a))
        .collect();
    let mut r = Reader {
        p,
        name,
        outside: false,
    };
    let (rows, cols) = r.extents(&g, taken[0]);
    for a in &taken[1..] {
        let (n, c) = r.extents(&g, a);
        if n != rows || c != 1 {
            let after = format!(
                ": nvertices={} ncols={} expected num_vertices={}",
                n as i32, cols as i32, rows as i32
            );
            return say(r.p, "malformed time-series data array in file ", &after);
        }
    }
    // (what the memory usually holds)
    if lost {
        kind = NIFTI_INTENT_NONE;
    }
    let t = format!(
        "INFO: Found {} {} DataArray\n",
        taken.len(),
        intent_to_string(kind)
    );
    r.p.put_out(t.as_bytes());
    let rows = rows.max(0) as usize;
    let mut values = Vec::with_capacity(taken.len());
    let count = taken.len();
    for a in taken.into_iter().filter(|a| a.intent == kind) {
        let mut v = if cols == 1 {
            r.values(a, rows, 1)?
        } else {
            let first = |i: usize| r.value(a, i, 0).map(sse::narrow);
            (0..rows).map(first).collect::<Result<_, Stop>>()?
        };
        if kind == LABEL {
            for x in v.iter_mut().filter(|x| **x == -1.0) {
                *x = 0.0;
            }
        }
        values.push(v);
    }
    values.resize(count, vec![0.0; rows]);
    Ok(Some(Frames {
        vertices: rows as i32,
        values,
    }))
}

/// `mrisReadGIFTIdanum(name)` with a surface of `vertices` vertices given (§107): what the file says of each vertex, for
/// `values::read_gifti`; nothing after a message.
pub(crate) fn read_onto(
    p: &mut Process,
    name: &[u8],
    vertices: usize,
) -> Result<Option<Values>, Stop> {
    let mut g = Gifti::new();
    let path = path_of(name);
    let image = if opens(p, name) {
        with(p, |out, notices| {
            g.read_image(&path, true, &FreeSurfer, out, notices)
        })
    } else {
        p.put_err(&text(&[
            b"** failed to open GIFTI XML file '",
            name,
            b"'\n",
        ]));
        None
    };
    let mut r = Reader {
        p,
        name,
        outside: false,
    };
    let Some(mut image) = image else {
        r.no::<()>("ERROR reading gifti", "")?;
        return Ok(None);
    };
    if image.version.as_deref() == Some(b"1") {
        image.version = Some(b"1.0".to_vec());
    }
    let fix = r.p.mode().fix();
    let valid = with(r.p, |out, notices| {
        g.valid_gifti_image(Some(&image), true, &FreeSurfer, fix, out, notices)
    });
    if !valid {
        r.no::<()>("GIFTI file", " is invalid!")?;
        return Ok(None);
    }
    let mut values = Values::none(vertices);
    if !image.labeltable.is_empty() {
        let Some(table) = r.label_table(&g, &image)? else {
            return Ok(None);
        };
        values.table = Some(table);
    }
    let arrays: Vec<&DataArray> = image.darray.iter().flatten().collect();
    Ok(r.arrays(&g, &image, &arrays, &mut values)?.map(|()| values))
}

/// `MRISwriteGIFTI(surface, NIFTI_INTENT_LABEL, name)` (§109.4): a region per vertex, by the table's colours.
pub(crate) fn write_labels(
    p: &mut Process,
    regions: &[i32],
    table: Option<&ColorTable>,
    name: &[u8],
) -> Result<i32, Stop> {
    let Some(table) = table else {
        p.note(&FS_398, "a surface without a colour table");
        if p.mode().reproduce() {
            return Err(Stop::Exit(139));
        }
        p.put_err(b"MRISwriteGIFTILabel: the surface has no colour table\n");
        return Ok(codes::BAD_PARM);
    };
    let named: Vec<(usize, &ColorTableEntry)> = table
        .entries
        .iter()
        .enumerate()
        .filter_map(|(k, e)| e.as_ref().map(|e| (k, e)))
        .filter(|(_, e)| !e.name.is_empty())
        .collect();
    if named.is_empty() {
        p.put_err(b"MRISwriteGIFTILabel: colortable is empty!\n");
        return Ok(codes::BAD_FILE);
    }
    let mut g = image(p);
    let mut colours = Vec::with_capacity(4 * named.len());
    for (k, e) in &named {
        g.labeltable.key.push(*k as i32);
        g.labeltable
            .label
            .push(Some(larmorx_io::gifti::cstr(&e.name)));
        colours.extend([e.rgbaf[0], e.rgbaf[1], e.rgbaf[2], 1.0].map(Some));
    }
    let there = table.entries.iter().flatten().count();
    if there > named.len() {
        p.note(&FS_397, "a colour table's entry without a name left out");
        if p.mode().reproduce() {
            for _ in named.len()..there {
                g.labeltable.key.push(0);
                g.labeltable.label.push(None);
                colours.extend([Some(0.0); 4]);
            }
        }
    }
    g.labeltable.rgba = Some(colours);
    let bytes = regions
        .iter()
        .flat_map(|&r| larmorx_fs_core::labels::ctabops::find_annotation(table, r).to_le_bytes())
        .collect();
    let mut da = array(LABEL, NIFTI_TYPE_INT32, regions.len(), 1, bytes);
    let called = match &named[..] {
        [_, (_, second)] => second.name.clone(),
        _ => b"node label".to_vec(),
    };
    add(&mut da.meta, "Name", &called);
    g.darray = vec![Some(da)];
    g.num_da = 1;
    Ok(save(p, g, name))
}
