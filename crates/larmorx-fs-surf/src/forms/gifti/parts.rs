// SPDX-License-Identifier: Apache-2.0
//! What a GIFTI file holds for a surface's vertices beside labels and one curvature (`specs/freesurfer-surfio.md` §107.4, §109.2, §109.5,
//! §109.6): colours, statistics, a surface with overlays; and a file's overlays read one by one, its regions from one array or with
//! a table of the caller's.

use larmorx_core::defects::{FS_388, FS_391, FS_394};

use super::*;

/// Numbers of the vertices that lie in one GIFTI file under one name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overlay {
    /// Its name in the file (its last part, without `.gii`), when it has one.
    pub name: Option<Vec<u8>>,
    /// What the numbers are, as the file says (`ShapeDataType`); empty when it does not.
    pub what: Vec<u8>,
    /// GIFTI's intent: [`SHAPE_INTENT`] or a statistic's.
    pub intent: i32,
    /// A number per vertex, frame by frame.
    pub frames: Vec<Vec<f32>>,
}

/// `NIFTI_INTENT_SHAPE`.
pub const SHAPE_INTENT: i32 = SHAPE;
/// `NIFTI_INTENT_NODE_INDEX` in nifti1.h (the reader beside this module has another number for it, and is given its own).
const SPARSE: i32 = 2002;
/// `NIFTI_INTENT_UNIFORM`.
pub const UNIFORM_INTENT: i32 = 16;

/// An intent's name in GIFTI files (`NIFTI_INTENT_TTEST`).
pub fn intent_name(intent: i32) -> String {
    intent_to_string(intent).to_owned()
}

fn floats_of(intent: i32, v: &[f32]) -> DataArray {
    let bytes = v.iter().flat_map(|v| v.to_le_bytes()).collect();
    array(intent, NIFTI_TYPE_FLOAT32, v.len(), 1, bytes)
}

/// An overlay's arrays: one for a shape, one a frame for statistics.
fn arrays_of(o: &Overlay) -> Vec<Option<DataArray>> {
    let one = |v: &Vec<f32>| {
        let mut da = floats_of(o.intent, v);
        if o.intent == SHAPE {
            if let Some(n) = &o.name {
                add(&mut da.meta, "Name", n);
            }
            add(&mut da.meta, "ShapeDataType", &o.what);
        } else {
            add(
                &mut da.meta,
                "Intent_code",
                intent_name(o.intent).as_bytes(),
            );
            if o.intent == UNIFORM_INTENT {
                add(&mut da.meta, "Intent_p1", b"0");
                add(&mut da.meta, "Intent_p2", b"1");
            }
        }
        Some(da)
    };
    o.frames.iter().map(one).collect()
}

/// An overlay in a file of its own (§109.5): 0, or the error's code after a message.
pub fn write_overlay(p: &mut Process, o: &Overlay, name: &[u8]) -> i32 {
    write_overlays(p, std::slice::from_ref(o), name)
}

fn write_overlays(p: &mut Process, overlays: &[Overlay], name: &[u8]) -> i32 {
    let mut g = image(p);
    g.darray = overlays.iter().flat_map(arrays_of).collect();
    g.num_da = g.darray.len() as i32;
    save(p, g, name)
}

/// A number per vertex in a file that says no more about them.
pub fn write_numbers(p: &mut Process, v: &[f32], name: &[u8]) -> i32 {
    write_shape(p, v, name, None)
}

/// A file with what every file says and nothing else.
pub fn write_nothing(p: &mut Process, name: &[u8]) -> i32 {
    let g = image(p);
    save(p, g, name)
}

/// Each vertex's colour, red, green, blue and 1, from its region's number (§109.2).
pub fn write_colours(p: &mut Process, regions: &[i32], name: &[u8]) -> i32 {
    let mut g = image(p);
    let part = |b: i32| (f64::from(b & 255) / 255.0) as f32;
    let of = |&r: &i32| [part(r), part(r >> 8), part(r >> 16), 1.0];
    let bytes = regions.iter().flat_map(of).flat_map(f32::to_le_bytes);
    let da = array(
        RGBA_VECTOR,
        NIFTI_TYPE_FLOAT32,
        regions.len(),
        4,
        bytes.collect(),
    );
    g.darray = vec![Some(da)];
    g.num_da = 1;
    save(p, g, name)
}

/// A surface and overlays of its vertices in one file (`MRISwriteGIFTICombined`, §109.6): 0, or the error's code after a message.
pub fn write_combined(
    p: &mut Process,
    s: &Surface,
    overlays: &[Overlay],
    name: &[u8],
) -> Result<i32, Stop> {
    let path = path_of(name);
    if std::fs::File::create(&path).is_err() {
        p.put_err(&text(&[
            b"** failed to open '",
            name,
            b"' for gifti write\nMRISwriteGIFTICombined: couldn't write image\n",
        ]));
        return Ok(codes::BAD_FILE);
    }
    // each file is written once, and the overlays' arrays put behind the surface's: nothing is packed twice
    let code = write_overlays(p, overlays, name);
    let theirs = std::fs::read(&path).unwrap_or_default();
    let arrays = between(&theirs, b"<DataArray", b"</GIFTI>").map(<[u8]>::to_vec);
    let code = match code {
        0 => write_surface(p, s, name)?,
        code => code,
    };
    let own = std::fs::read(&path).unwrap_or_default();
    let (Some(arrays), Some(before), 0) = (arrays, between(&own, b"", b"</GIFTI>"), code) else {
        return Ok(code);
    };
    let count = format!("NumberOfDataArrays=\"{}\"", 2 + overlays.len());
    let said = b"NumberOfDataArrays=\"2\"";
    let at = before.windows(said.len()).position(|w| w == said);
    let at = at.unwrap_or_default();
    let whole = [
        &before[..at],
        count.as_bytes(),
        &before[at + said.len()..],
        &arrays,
        &own[before.len()..],
    ];
    if let Err(e) = std::fs::write(&path, whole.concat()) {
        p.errno = larmorx_fs_core::io::errno_of(&e);
        return Ok(codes::BAD_FILE);
    }
    Ok(0)
}

/// What stands from the line of `first` to the last `last`.
fn between<'a>(text: &'a [u8], first: &[u8], last: &[u8]) -> Option<&'a [u8]> {
    let end = text.windows(last.len()).rposition(|w| w == last)?;
    if first.is_empty() {
        return Some(&text[..end]);
    }
    let start = text.windows(first.len()).position(|w| w == first)?;
    let line = text[..start].iter().rposition(|&b| b == b'\n');
    Some(&text[line.map_or(0, |i| i + 1)..end])
}

/// A file read and looked at (§107.1, steps 1 to 3); nothing after a message.
fn opened(p: &mut Process, name: &[u8]) -> Result<Option<(Gifti, GiftiImage)>, Stop> {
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
        return r.no("ERROR reading gifti", "");
    };
    match image.version.as_deref() {
        Some(b"1") => image.version = Some(b"1.0".to_vec()),
        None if r.p.mode().reproduce() => {
            r.p.note(&FS_395, "FreeSurfer's crash on a file without a version");
            return Err(Stop::Exit(139));
        }
        None => {
            let how = "a file without a version read (FreeSurfer crashes)";
            r.p.note(&FS_395, how);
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
    for da in image
        .darray
        .iter_mut()
        .flatten()
        .filter(|d| d.intent == SPARSE)
    {
        da.intent = NODE_INDEX;
    }
    Ok(Some((g, image)))
}

/// A name's last part (what stands before slashes at its end) without `.gii`.
fn last_name(name: &[u8]) -> Vec<u8> {
    let end = name.iter().rposition(|&b| b != b'/');
    let last = match end {
        None if name.is_empty() => b".",
        None => b"/",
        Some(k) => crate::names::last_part(&name[..=k]),
    };
    last.strip_suffix(b".gii").unwrap_or(last).to_vec()
}

fn last(image: &GiftiImage, intent: i32) -> Option<&DataArray> {
    let mut arrays = image.darray.iter().flatten().rev();
    arrays.find(|d| d.intent == intent)
}

impl Reader<'_> {
    /// Step 6 (§107.1): the colour table of the vertices' regions, the caller's or the file's; nothing after a message.
    fn table(
        &mut self,
        g: &Gifti,
        image: &GiftiImage,
        given: Option<&ColorTable>,
    ) -> Read<Option<ColorTable>> {
        let labels = image.labeltable.len();
        let own = if image.labeltable.is_empty() {
            None
        } else {
            match self.label_table(g, image)? {
                Some(t) => Some(t),
                None => return Ok(None),
            }
        };
        let table = if let Some(t) = given {
            self.p
                .put_out(b"mrisReadGIFTIdanum: Use Customized Colortable\n");
            Some(t.clone())
        } else {
            own
        };
        let entries = table.as_ref().map(|t| t.entries.iter().flatten().count());
        if let Some(entries) = entries.filter(|&n| labels > 0 && n != labels) {
            let t = format!(
                "mrisReadGIFTIdanum: ct_entries:{entries} != labeltable_entries:{labels}\n"
            );
            self.p.put_err(t.as_bytes());
            return Ok(None);
        }
        Ok(Some(table))
    }

    /// The arrays `which` alone, by their numbers in the file.
    fn some(
        &mut self,
        g: &Gifti,
        image: &GiftiImage,
        which: &[usize],
        to: &mut Values,
    ) -> Read<()> {
        // (an array of positions is passed over)
        let passed = array(NIFTI_INTENT_POINTSET, NIFTI_TYPE_FLOAT32, 0, 1, Vec::new());
        let all: Vec<&DataArray> = image.darray.iter().flatten().collect();
        let kept = |(k, d)| if which.contains(&k) { d } else { &passed };
        let some: Vec<&DataArray> = all.into_iter().enumerate().map(kept).collect();
        self.arrays(g, image, &some, to)
    }

    /// The numbers of array `k` for an overlay, one per vertex; nothing after a message.
    fn overlay(
        &mut self,
        g: &Gifti,
        da: &DataArray,
        k: usize,
        of: &[usize],
        n: usize,
    ) -> Read<Vec<f32>> {
        let (rows, cols) = self.extents(g, da);
        if rows < 1 || rows != n as i64 || cols > 1 {
            let after = format!(
                ": num_vertices={} num_cols={} expected nvertices={n}, num_cols=1",
                rows as i32, cols as i32
            );
            return self.no(&format!("malformed data array [{k}] in file"), &after);
        }
        let t = format!(
            "INFO: {} data in array #{k} in file ",
            intent_name(da.intent)
        );
        let t = text(&[t.as_bytes(), self.name, b" saved as MRI\n"]);
        self.p.put_err(&t);
        let v = self.values(da, n, 1)?;
        if of.is_empty() {
            return Ok(Some(v));
        }
        let mut placed = vec![0f32; n];
        for (&at, v) in of.iter().zip(v) {
            if let Some(to) = placed.get_mut(at) {
                *to = v;
            }
        }
        Ok(Some(placed))
    }
}

/// The regions of a surface's `vertices` vertices in a file (`mrisReadGIFTIdanum` with a surface given): from every array, or from array
/// `only`; `table`: colours that take the place of the file's. Nothing after a message; true beside the regions of a file that holds a
/// surface too, to which FreeSurfer gives them.
pub fn read_regions(
    p: &mut Process,
    name: &[u8],
    vertices: usize,
    only: Option<i32>,
    table: Option<&ColorTable>,
) -> Result<Option<(Values, bool)>, Stop> {
    let Some((g, image)) = opened(p, name)? else {
        return Ok(None);
    };
    let mut r = Reader {
        p,
        name,
        outside: false,
    };
    let mut n = vertices;
    let mut own = false;
    if let (Some(at), Some(tri)) = (
        last(&image, NIFTI_INTENT_POINTSET),
        last(&image, NIFTI_INTENT_TRIANGLE),
    ) {
        let Some(s) = r.surface(&g, at, tri)? else {
            return Ok(None);
        };
        (n, own) = (s.mesh.vertices(), true);
    }
    let mut values = Values::none(n);
    let Some(table) = r.table(&g, &image, table)? else {
        return Ok(None);
    };
    values.table = table;
    let count = image.darray.iter().flatten().count();
    let which: Vec<usize> = match only {
        None => (0..count).collect(),
        Some(k) => match usize::try_from(k).ok().filter(|&k| k < count) {
            Some(k) => vec![k],
            None => {
                r.p.note(&FS_388, "an array the file does not have");
                if r.p.mode().reproduce() {
                    return Err(Stop::Exit(139));
                }
                return r.no(&format!("data array {k} is not in file"), "");
            }
        },
    };
    Ok(r.some(&g, &image, &which, &mut values)?
        .map(|()| (values, own)))
}

/// A file's surface and its overlays one by one (§107.4 with overlays); nothing after a message.
pub fn read_overlays(
    p: &mut Process,
    name: &[u8],
) -> Result<Option<(Surface, Vec<Overlay>)>, Stop> {
    let Some((g, image)) = opened(p, name)? else {
        return Ok(None);
    };
    let mut r = Reader {
        p,
        name,
        outside: false,
    };
    let places = (
        last(&image, NIFTI_INTENT_POINTSET),
        last(&image, NIFTI_INTENT_TRIANGLE),
    );
    let Some(table) = (match places {
        (Some(_), Some(_)) => r.table(&g, &image, None)?,
        _ => return r.no("mris is NULL! found when parsing file", ""),
    }) else {
        return Ok(None);
    };
    let (Some(at), Some(tri)) = places else {
        return Ok(None);
    };
    let Some(mut s) = r.surface(&g, at, tri)? else {
        return Ok(None);
    };
    let n = s.mesh.vertices();
    let mut values = Values::none(n);
    values.table = table;
    let mut overlays: Vec<Overlay> = Vec::new();
    // (the numbers' vertices, when the file says them)
    let mut of: Vec<usize> = Vec::new();
    let mut run = None;
    // (FreeSurfer's run: a shape does not end it, and what follows its second array is written outside a volume)
    let mut theirs = (0, 0);
    for (k, da) in image.darray.iter().flatten().enumerate() {
        match da.intent {
            NIFTI_INTENT_POINTSET | NIFTI_INTENT_TRIANGLE => {}
            NODE_INDEX | LABEL | VECTOR | RGB_VECTOR | RGBA_VECTOR | GENMATRIX => {
                // (the vertices of a file that names them stand in its first array)
                let which = if of.is_empty() { vec![k] } else { vec![0, k] };
                if r.some(&g, &image, &which, &mut values)?.is_none() {
                    return Ok(None);
                }
                if da.intent == NODE_INDEX {
                    let (rows, _) = r.extents(&g, da);
                    for row in 0..rows as usize {
                        of.push(r.integer(da, row, 0)? as usize);
                    }
                }
            }
            intent => {
                let Some(v) = r.overlay(&g, da, k, &of, n)? else {
                    return Ok(None);
                };
                if intent != SHAPE {
                    if theirs.1 > 1 && r.p.mode().reproduce() {
                        r.p.note(&FS_394, "FreeSurfer's crash");
                        return Err(Stop::Exit(139));
                    }
                    let same = theirs.0 == intent && theirs.1 > 0;
                    theirs = (intent, if same { theirs.1 + 1 } else { 1 });
                }
                let beside = if intent == SHAPE {
                    &mut values.curvature
                } else {
                    &mut values.value
                };
                beside.clone_from(&v);
                if intent == SHAPE {
                    run = None;
                    let called = entry(&da.meta, b"Name").map(last_name);
                    let what = entry(&da.meta, b"ShapeDataType");
                    if what.is_none() {
                        let how = "a kind of numbers that the file does not say left empty";
                        r.p.note(&FS_391, how);
                    }
                    overlays.push(Overlay {
                        name: called,
                        what: what.unwrap_or_default().to_vec(),
                        intent,
                        frames: vec![v],
                    });
                } else if run == Some(intent) {
                    let o = overlays.last_mut().expect("the run's first array");
                    o.frames.push(v);
                } else {
                    run = Some(intent);
                    overlays.push(Overlay {
                        intent,
                        frames: vec![v],
                        ..Overlay::default()
                    });
                }
            }
        }
    }
    s.values = Some(Box::new(values));
    Ok(Some((s, overlays)))
}
