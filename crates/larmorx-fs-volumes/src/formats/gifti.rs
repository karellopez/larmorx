// SPDX-License-Identifier: Apache-2.0
//! GIFTI files as volumes (`specs/freesurfer-surfio.md` §110, §107.1, §107.3, §109.1): a column a vertex, a frame a data
//! array. The files themselves are read and written by larmorx's port of gifticlib ([`larmorx_io::gifti`]).

use larmorx_core::cfmt::Streams;
use larmorx_core::cscan::sscanf_f32;
use larmorx_core::defects::{FS_389, FS_395, FS_521, FS_522, Notices};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::errno_of;
use larmorx_fs_core::mri::ctab::{ColorTable, ColorTableEntry};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_io::gifti::{
    self as gii, DataArray, Dialect, Gifti, GiftiImage, intent_from_string, intent_to_string,
};

use super::nrrd::Told;
use crate::text::floats;

/// FreeSurfer's two changes to gifticlib: any version that reads as 1, and coordinate systems of time series.
struct FreeSurfers;

impl Dialect for FreeSurfers {
    fn check_version(&self, image: &GiftiImage, whine: bool, out: &mut dyn Streams) -> i32 {
        // (no version reads as 0, and so does what it is compared with)
        let version = image.version.as_ref();
        let read = version.and_then(|v| sscanf_f32(v)).unwrap_or(0.0);
        let good = version.is_none() || read == 1.0;
        if !good && whine {
            let text = floats("** invalid: gim version = %f, expected %f\n", &[read, 1.0]);
            out.err(&String::from_utf8_lossy(&text));
        }
        i32::from(!good)
    }

    fn coordsys_intent_message(&self, index: i32, intent: i32) -> Option<String> {
        let known = [gii::NIFTI_INTENT_POINTSET, gii::NIFTI_INTENT_TIME_SERIES];
        (!known.contains(&intent)).then(|| {
            format!(
                "** DA[{index}] has coordsys with intent {} (should be {} or {})\n",
                intent_to_string(intent),
                intent_to_string(known[0]),
                intent_to_string(known[1])
            )
        })
    }
}

/// The volume's own intents (`MGZ_INTENT_*`).
const LABELS: i32 = 1;
const SHAPE: i32 = 2;
const SERIES: i32 = 5;

/// Notices of the port passed on.
fn pass(p: &mut Process, notices: Notices) {
    for notice in notices.into_vec() {
        p.note(notice.defect, notice.detail);
    }
}

/// `MRISreadGiftiAsMRI`.
pub(super) fn read(p: &mut Process, name: &[u8], volume: bool) -> Result<Option<Mri>, Stop> {
    let mut lib = Gifti::new();
    let mut notices = Notices::new(p.mode());
    let fix = notices.fix();
    let path = path_of(name);
    let dialect = FreeSurfers;
    if let Err(e) = std::fs::File::open(&path) {
        p.errno = errno_of(&e);
    }
    let read = lib.read_image(&path, true, &dialect, &mut Told(p), &mut notices);
    let Some(mut image) = read else {
        pass(p, notices);
        p.put_err(b"MRISreadGiftiAsMRI: gifti_read_image() returned NULL\n");
        return Ok(None);
    };
    match image.version.as_deref() {
        Some(b"1") => image.version = Some(b"1.0".to_vec()),
        None => {
            p.note(&FS_395, "read as version 1.0");
            if !fix {
                return Err(Stop::Exit(139));
            }
        }
        _ => {}
    }
    let valid = lib.valid_gifti_image(
        Some(&image),
        true,
        &dialect,
        fix,
        &mut Told(p),
        &mut notices,
    );
    pass(p, notices);
    if !valid {
        let text = [b"MRISreadGiftiAsMRI: GIFTI file ", name, b" is invalid!\n"];
        p.put_err(&text.concat());
        return Ok(None);
    }
    let known = ["TIME_SERIES", "SHAPE", "NONE", "NORMAL", "LABEL"]
        .map(|n| intent_from_string(format!("NIFTI_INTENT_{n}").as_bytes()));
    let arrays: Vec<&DataArray> = image.darray.iter().flatten().collect();
    let first = known
        .into_iter()
        .find(|&i| arrays.iter().any(|a| a.intent == i));
    let Some(intent) = first else {
        let text = [
            b"MRISreadGiftiAsMRI: no overlay data found in file ",
            name,
            b"\n",
        ];
        p.put_err(&text.concat());
        return Ok(None);
    };
    // (FreeSurfer counts the arrays of every such intent, and then looks for one it has not read)
    let mixed = arrays.iter().any(|a| a.intent != intent);
    if mixed {
        p.note(&FS_521, "the first intent's arrays alone");
    }
    let counted: Vec<&DataArray> = arrays
        .iter()
        .copied()
        .filter(|a| a.intent == intent || mixed && !fix && known.contains(&a.intent))
        .collect();
    let (mut vertices, mut columns) = (0, 0);
    for (k, array) in counted.iter().enumerate() {
        let (rows, cols) = rows_and_columns(p, &lib, array);
        if k == 0 {
            (vertices, columns) = (rows, cols);
        }
        if k > 0 && (rows != vertices || cols != 1) {
            let text = format!(
                ": nvertices={} ncols={} expected num_vertices={}\n",
                rows as i32, columns as i32, vertices as i32
            );
            let before = b"MRISreadGiftiAsMRI: malformed time-series data array in file ";
            p.put_err(&[&before[..], name, text.as_bytes()].concat());
            return Ok(None);
        }
    }
    let frames = counted.len() as i32;
    let lost = mixed && !fix;
    let told = if lost {
        "NIFTI_INTENT_NONE"
    } else {
        intent_to_string(intent)
    };
    p.put_out(format!("INFO: Found {frames} {told} DataArray\n").as_bytes());
    let own = match intent {
        i if i == known[4] => LABELS,
        i if i == known[1] => SHAPE,
        i if i == known[0] => SERIES,
        _ => 0,
    };
    let own = if lost { 0 } else { own };
    let mut table = None;
    if own == LABELS && !image.labeltable.is_empty() {
        let Some(read) = colours(p, &lib, &image, name)? else {
            return Ok(None);
        };
        table = Some(read);
    }
    let kind = if own == LABELS && volume {
        types::INT
    } else {
        types::FLOAT
    };
    let mut m = match volume {
        true => p.mri_alloc_sequence(vertices as i32, 1, 1, kind, frames)?,
        false => p.mri_alloc_header(vertices as i32, 1, 1, kind, frames)?,
    };
    m.intent = own;
    m.version = own << 8 | 1;
    m.ct = table;
    let mut more = Notices::new(p.mode());
    let step = lib.get_meta_value(&arrays[0].meta, b"TimeStep", &mut Told(p), &mut more);
    let step = step.and_then(|v| v.as_deref().and_then(sscanf_f32));
    if let Some(step) = step {
        m.tr = step;
    }
    if !volume || lost {
        return Ok(Some(m));
    }
    for (f, array) in counted.iter().enumerate() {
        for v in 0..vertices as i32 {
            let mut value = p.gifti_get_da_value_2d(Some(array), v, 0)? as f32;
            if own == LABELS && value == -1.0 {
                value = 0.0;
            }
            p.mri_set_vox_val(&mut m, v, 0, 0, f as i32, value, 0)?;
        }
    }
    Ok(Some(m))
}

/// An array's vertices and values each: its rows and columns, or the other way round where it is column-major.
fn rows_and_columns(p: &mut Process, lib: &Gifti, array: &DataArray) -> (i64, i64) {
    let (rows, columns, _) = lib.da_rows_cols(array, &mut Told(p));
    match array.ind_ord {
        gii::GIFTI_IND_ORD_COL_MAJOR => (columns, rows),
        _ => (rows, columns),
    }
}

/// The label table as a colour table (§107.3); none after its message.
fn colours(
    p: &mut Process,
    lib: &Gifti,
    image: &GiftiImage,
    name: &[u8],
) -> Result<Option<ColorTable>, Stop> {
    let table = &image.labeltable;
    let who = [b"readLabelTable(", name, b"): "].concat();
    let mut notices = Notices::new(p.mode());
    if !lib.valid_label_table(table, true, &mut Told(p), &mut notices) {
        p.put_err(&[&who[..], b"invalid labeltable found\n"].concat());
        return Ok(None);
    }
    let most = table.key.iter().copied().max().unwrap_or(-1);
    let mut out = ColorTable {
        entries: vec![None; (most + 1).max(0) as usize],
        version: 2,
        fname: name[..name.len().min(1023)].to_vec(),
        ..ColorTable::default()
    };
    let mut sets = Vec::new();
    if table.rgba.is_none() {
        p.set_random_seed(12);
        for _ in 0..table.len() {
            let mut set = [0f32, 0.0, 0.0, 1.0];
            for c in &mut set[..3] {
                *c = p.random_number(0.0, 1.0)? as f32;
            }
            sets.push(set);
        }
    } else if let Some(given) = &table.rgba {
        for set in given.chunks(4) {
            sets.push([0, 1, 2, 3].map(|k| set.get(k).copied().flatten().unwrap_or(0.0)));
        }
    }
    let mut set = 0;
    for (key, label) in table.key.iter().zip(&table.label) {
        let label = label.clone().unwrap_or_default();
        let Ok(place) = usize::try_from(*key) else {
            p.note(&FS_389, "an error");
            let text = format!("label key {key} is negative\n");
            p.put_err(&[&who[..], text.as_bytes()].concat());
            return Ok(None);
        };
        if let Some(there) = &out.entries[place] {
            let first = format!("Duplicate labelkey {key}:");
            let text = [
                &who[..],
                first.as_bytes(),
                &label,
                b", was ",
                &there.name,
                b"\n",
            ];
            p.put_out(&text.concat());
            continue;
        }
        let colour = sets.get(set).copied().unwrap_or_default();
        set += 1;
        out.entries[place] = Some(ColorTableEntry {
            name: label[..label.len().min(1023)].to_vec(),
            rgbaf: colour,
            rgbai: colour.map(|c| ((f64::from(c) * 256.0).floor() as i32).min(255)),
            ..ColorTableEntry::default()
        });
    }
    p.ctab_find_duplicate_names(&out);
    Ok(Some(out))
}

/// `mriWriteGifti`: the status.
pub(super) fn write(p: &mut Process, m: &Mri, name: &[u8]) -> Result<i32, Stop> {
    let mut lib = Gifti::new();
    let mut notices = Notices::new(p.mode());
    let fix = notices.fix();
    let mut image = GiftiImage {
        version: Some(b"1.0".to_vec()),
        ..GiftiImage::default()
    };
    let user = larmorx_fs_core::system::effective_user();
    let date = p.current_date_time(true);
    for (key, value) in [(&b"UserName"[..], user), (b"Date", Some(date))] {
        if let Some(value) = value {
            lib.add_to_meta(
                &mut image.meta,
                key,
                &value,
                true,
                &mut Told(p),
                &mut notices,
            );
        }
    }
    let g = &m.geom;
    let extent = [g.width, g.height, g.depth];
    let whole = extent[1] == 1 && extent[2] == 1;
    if !whole {
        p.note(
            &FS_522,
            if fix {
                "every voxel"
            } else {
                "the first row alone"
            },
        );
    }
    let [rows, slices] = if fix { [extent[1], extent[2]] } else { [1, 1] };
    let count = extent[0].wrapping_mul(rows).wrapping_mul(slices);
    let series = m.nframes > 1;
    for f in 0..m.nframes {
        let mut array = DataArray {
            intent: if series {
                gii::NIFTI_INTENT_TIME_SERIES
            } else {
                gii::NIFTI_INTENT_NONE
            },
            datatype: gii::NIFTI_TYPE_FLOAT32,
            ind_ord: gii::GIFTI_IND_ORD_ROW_MAJOR,
            num_dim: 1,
            encoding: gii::GIFTI_ENCODING_B64GZ,
            endian: gii::GIFTI_ENDIAN_LITTLE,
            nbyper: 4,
            nvals: i64::from(count),
            ..DataArray::default()
        };
        array.dims[0] = count;
        let mut data = Vec::with_capacity(4 * count.max(0) as usize);
        for z in 0..slices {
            for y in 0..rows {
                for x in 0..extent[0] {
                    let v = p.mri_get_vox_val(m, x, y, z, f, 0)?;
                    data.extend(v.to_le_bytes());
                }
            }
        }
        array.data = Some(data);
        if series {
            let step = floats("%f", &[m.tr]);
            lib.add_to_meta(
                &mut array.meta,
                b"TimeStep",
                &step,
                true,
                &mut Told(p),
                &mut notices,
            );
        }
        image.darray.push(Some(array));
    }
    image.num_da = image.darray.len() as i32;
    let dialect = FreeSurfers;
    let valid = lib.valid_gifti_image(
        Some(&image),
        true,
        &dialect,
        fix,
        &mut Told(p),
        &mut notices,
    );
    let status = if !valid {
        let text = [b"mriWriteGifti: GIFTI file ", name, b" is invalid!\n"];
        p.put_err(&text.concat());
        codes::BAD_FILE
    } else if lib.write_image(&mut image, &path_of(name), true, &mut Told(p), &mut notices) != 0 {
        p.put_err(b"mriWriteGifti: couldn't write image\n");
        codes::BAD_FILE
    } else {
        0
    };
    pass(p, notices);
    Ok(status)
}
