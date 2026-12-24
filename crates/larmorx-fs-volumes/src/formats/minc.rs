// SPDX-License-Identifier: Apache-2.0
//! MINC 1 files (`specs/freesurfer-io.md` §128, §130), read and written by larmorx's port of MINC 1.5.1
//! ([`larmorx_io::minc`]) as FreeSurfer's own copy of MINC behaves.

use larmorx_core::cfmt::Streams;
use larmorx_core::defects::{
    FS_58, FS_742, FS_743, FS_744, FS_745, FS_746, FS_747, FS_748, FS_775, FS_788, FS_797, Notices,
};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::xfmfile::invert_4x4;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::{BUILD_ROOT, codes};
use larmorx_fs_core::{Process, Stop};
use larmorx_io::minc::{
    self as mnc, Ctx, Dialect, Exit, PkgSite, Session, Status, Volume, get_minc_file_n_dimensions,
    input_more_of_volume, output_volume, start_volume_input,
};
use larmorx_io::xfm;

use super::nrrd::Told;
use super::{field_of_view, refuse, volume_or_header};

/// netCDF's types.
const BYTE: i32 = 1;
const CHAR: i32 = 2;
const SHORT: i32 = 3;
const LONG: i32 = 4;
const FLOAT: i32 = 5;
const DOUBLE: i32 = 6;

/// Its inverse of a transform's matrix (`specs/freesurfer-io.md` §45).
struct Inverse;

impl xfm::Dialect for Inverse {
    fn invert(&self, t: &xfm::Transform, streams: &mut dyn Streams) -> Option<xfm::Transform> {
        invert_4x4(t)
            .map_err(|why| streams.out(&format!("invert_4x4_matrix failed, {why}\n")))
            .ok()
    }
}

/// FreeSurfer's copy of MINC.
struct FreeSurfers {
    reproduce: bool,
}

impl FreeSurfers {
    fn end(&self, place: &str, streams: &mut dyn Streams) -> Option<Exit> {
        streams.err(&format!("{BUILD_ROOT}/packages/minc/{place}\n"));
        Some(Exit { status: 1 })
    }
}

impl Dialect for FreeSurfers {
    fn pkg_error(
        &self,
        site: PkgSite,
        _code: i32,
        _message: &str,
        streams: &mut dyn Streams,
    ) -> Option<Exit> {
        let few = "Variable has too few dimensions to be an image";
        let (file, line, what) = match site {
            PkgSite::Uncompress => ("netcdf_convenience", 402, "Cannot uncompress the file"),
            PkgSite::AttNonNumeric => ("netcdf_convenience", 786, "Non-numeric datatype"),
            PkgSite::AttGetAlloc => ("netcdf_convenience", 801, "miattget"),
            PkgSite::AttNonScalar => ("netcdf_convenience", 899, "Attribute is not a scalar value"),
            PkgSite::AttNonChar => ("netcdf_convenience", 940, "Non-character datatype"),
            PkgSite::VarNonNumeric => ("value_conversion", 229, "Non-numeric datatype"),
            PkgSite::VarLoopAlloc => ("value_conversion", 490, "MI_var_loop"),
            PkgSite::IcvNonNumeric => ("image_conversion", 1015, "Non-numeric datatype"),
            PkgSite::IcvNotAttached => (
                "image_conversion",
                1328,
                "ICV is not attached to an image variable",
            ),
            PkgSite::IcvTooFewDims => ("image_conversion", 2599, few),
            PkgSite::IcvTooFewDimsVector => ("image_conversion", 2612, few),
            _ => return None,
        };
        self.end(&format!("minc_{file}.c:{line} {what}"), streams)
    }

    fn logs_entry_point(&self) -> bool {
        false
    }

    fn decompresses(&self, notices: &mut Notices) -> bool {
        notices.add(&FS_788, "a compressed file");
        !self.reproduce
    }

    fn bad_data_type(&self, _nc_type: i32, streams: &mut dyn Streams) -> Option<Exit> {
        self.end("minc_volume_io.c:2289 bad nc_data_type", streams)
    }

    fn default_range(
        &self,
        nc_type: i32,
        notices: &mut Notices,
        streams: &mut dyn Streams,
    ) -> Option<Exit> {
        if nc_type == DOUBLE {
            notices.add(&FS_775, "an image of doubles");
            if self.reproduce {
                return self.end("minc_convenience.c:568 bad data type", streams);
            }
        }
        None
    }

    fn irregular_spacing(&self, _widths: bool, streams: &mut dyn Streams) -> Option<Exit> {
        self.end(
            "minc_volume_io.c:2035 set_volume_irregular_starts NYI",
            streams,
        )
    }

    fn cache_threshold(&self) -> Option<i64> {
        None
    }

    fn xfm(&self) -> &dyn xfm::Dialect {
        &Inverse
    }

    fn zero_direction_cosine(&self, streams: &mut dyn Streams) -> Option<Exit> {
        streams.err("Warning: zero length direction cosine in set_volume_direction_cosine()\n");
        Some(Exit { status: 1 })
    }

    fn output_dimension_names(
        &self,
        names: &[Vec<u8>],
        notices: &mut Notices,
        streams: &mut dyn Streams,
    ) -> Option<Exit> {
        if names.len() <= 3 {
            return None;
        }
        notices.add(&FS_797, "a volume of several frames");
        self.reproduce.then(|| {
            streams.err("convert_spatial_axis_to_dim_name, bad axis\n");
            Exit { status: 1 }
        })
    }
}

/// Runs a call of the port with a process's streams, its notices passed on.
fn with<T>(
    p: &mut Process,
    session: &mut Session,
    call: impl FnOnce(&mut Session, &mut Ctx) -> Result<T, Exit>,
) -> Result<T, Stop> {
    let dialect = FreeSurfers {
        reproduce: p.mode().reproduce(),
    };
    let mut notices = Notices::new(p.mode());
    let done = {
        let mut told = Told(p);
        let mut c = Ctx {
            streams: &mut told,
            notices: &mut notices,
            dialect: &dialect,
        };
        call(session, &mut c)
    };
    for notice in notices.into_vec() {
        p.note(notice.defect, notice.detail);
    }
    done.map_err(|e| Stop::Exit(e.status))
}

fn names() -> Vec<Vec<u8>> {
    ["xspace", "yspace", "zspace", "time"]
        .map(|n| n.as_bytes().to_vec())
        .to_vec()
}

/// `mincRead`.
pub(super) fn read(p: &mut Process, name: &[u8], volume: bool) -> Result<Option<Mri>, Stop> {
    let bad = codes::BAD_PARM;
    if std::fs::File::open(path_of(name)).is_err() {
        let text = [b"mincRead(): can't find file ", name].concat();
        return Ok(refuse(p, codes::BAD_FILE, &text));
    }
    let fix = !p.mode().reproduce();
    let mut session = Session::new();
    let n = with(p, &mut session, |s, c| {
        get_minc_file_n_dimensions(s, c, name)
    })?;
    let not_known = |p: &mut Process, n: i32| {
        let text = format!("mincRead(): {n} dimensions in file; expecting 3 or 4");
        Ok(refuse(p, bad, text.as_bytes()))
    };
    if n > 4 {
        p.note(&FS_745, if fix { "refused" } else { "FreeSurfer's crash" });
        return if fix {
            not_known(p, n)
        } else {
            Err(Stop::Exit(139))
        };
    }
    let unread = [b"mincRead(): error reading volume from file ", name].concat();
    if n < 1 {
        return Ok(refuse(p, bad, &unread));
    }
    let mut made: Option<Volume> = None;
    let all = names();
    let read = with(p, &mut session, |s, c| {
        let own = mnc::volume::MI_ORIGINAL_TYPE;
        let started = start_volume_input(
            s,
            c,
            name,
            n,
            Some(&all),
            own,
            false,
            0.0,
            0.0,
            true,
            &mut made,
            None,
        )?;
        let (Status::Ok, Some(mut input)) = started else {
            return Ok(false);
        };
        if let Some(v) = made.as_mut() {
            while input_more_of_volume(s, c, v, &mut input)?.0 {}
        }
        mnc::delete_volume_input(s, c, input)?;
        Ok(true)
    })?;
    let Some(mut v) = made.filter(|_| read) else {
        return Ok(refuse(p, bad, &unread));
    };
    if !(3..=4).contains(&n) {
        return not_known(p, n);
    }
    let kind = match v.nc_data_type {
        BYTE | CHAR => types::UCHAR,
        SHORT => types::SHORT,
        LONG => types::LONG,
        FLOAT | DOUBLE => types::FLOAT,
        _ => {
            let text = [b"mincRead(): bad data type () in input file ", name].concat();
            return Ok(refuse(p, bad, &text));
        }
    };
    let size = [v.sizes[0], v.sizes[1], v.sizes[2]];
    let frames = v.sizes.get(3).copied().unwrap_or(1);
    // (the voxels a type of FreeSurfer's does not hold)
    let count = v.data.as_ref().map_or(0, mnc::VolumeData::len);
    let over = |most: f64| {
        let data = v.data.as_ref();
        data.is_some_and(|d| (0..count).any(|k| !(0.0..=most).contains(&d.get(k))))
    };
    let mut kept = kind;
    if volume && v.signed_flag && kind == types::UCHAR && over(255.0) {
        p.note(&FS_742, if fix { "their values" } else { "their bytes" });
        kept = if fix { types::SHORT } else { kind };
    } else if volume && !v.signed_flag && kind == types::SHORT && over(32767.0) {
        p.note(&FS_743, if fix { "their values" } else { "their bytes" });
        kept = if fix { types::INT } else { kind };
    }
    let mut m = volume_or_header(p, size, frames, kept, volume)?;
    let dialect = FreeSurfers { reproduce: !fix };
    let middle = [0, 1, 2].map(|k| f64::from(size[k]) / 2.0);
    let at = [middle[0], middle[1], middle[2], 0.0];
    let centre = v.convert_voxel_to_world(&at[..n as usize], &dialect, &mut Told(p));
    let g = &mut m.geom;
    let steps = [0, 1, 2].map(|k| v.separations[k]);
    [g.xsize, g.ysize, g.zsize] = steps.map(|s| s.abs() as f32);
    let axis =
        |k: usize| v.direction_cosines[k].map(|c| if steps[k] < 0.0 { -c } else { c } as f32);
    [g.x, g.y, g.z] = [axis(0), axis(1), axis(2)];
    g.c = centre.map(|c| c as f32);
    g.ras_good_flag = 1;
    (m.ps, m.thick) = (m.geom.xsize, m.geom.zsize);
    field_of_view(&mut m, |n, size| (f64::from(size * n as f32) / 2.0) as f32);
    if !volume {
        return Ok(Some(m));
    }
    let [w, h, d] = size.map(|n| n.max(0) as usize);
    let frames = frames.max(0) as usize;
    if kind == types::LONG {
        p.note(&FS_744, "one number a voxel");
    }
    let bytes = m.bytes_per_vox as usize;
    let voxels = m.voxels.as_deref_mut().unwrap_or_default();
    for f in 0..frames {
        for z in 0..d {
            for y in 0..h {
                let row = (((f * d + z) * h + y) * w) * bytes;
                for x in 0..w {
                    let value = v.voxel_value(&[x, y, z, f][..n as usize]);
                    let to = row + x * bytes;
                    match kept {
                        types::UCHAR => voxels[to] = value as i64 as u8,
                        types::SHORT => {
                            voxels[to..to + 2]
                                .copy_from_slice(&(value as i64 as i16).to_le_bytes());
                        }
                        types::INT => {
                            voxels[to..to + 4].copy_from_slice(&(value as i32).to_le_bytes());
                        }
                        types::LONG if fix => {
                            voxels[to..to + 8].copy_from_slice(&(value as i64).to_le_bytes());
                        }
                        types::LONG => {
                            // (the low halves, two to a voxel)
                            let to = row + 4 * x;
                            let low = (value as i64 as i32).to_le_bytes();
                            voxels[to..to + 4].copy_from_slice(&low);
                        }
                        _ => voxels[to..to + 4].copy_from_slice(&(value as f32).to_le_bytes()),
                    }
                }
            }
        }
    }
    Ok(Some(m))
}

/// `mincWrite`: the status.
pub(super) fn write(p: &mut Process, m: &mut Mri, name: &[u8]) -> Result<i32, Stop> {
    let fix = !p.mode().reproduce();
    let g = &mut m.geom;
    if g.ras_good_flag == 0 {
        [g.x, g.y, g.z] = [[-1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]];
        g.c = [0.0; 3];
    }
    let (nc_type, signed) = match m.kind {
        types::UCHAR => (BYTE, false),
        types::SHORT => (SHORT, true),
        types::INT | types::LONG => (LONG, true),
        types::FLOAT => (FLOAT, true),
        kind => {
            let text = format!("mincWrite(): bad data type ({kind}) in mri structure");
            refuse::<()>(p, codes::BAD_PARM, text.as_bytes());
            return Ok(codes::BAD_PARM);
        }
    };
    let g = &m.geom;
    let size = [g.width, g.height, g.depth];
    let frames = m.nframes;
    let count = size
        .iter()
        .fold(frames.max(0) as usize, |n, &e| n * e.max(0) as usize);
    if m.voxels.is_none() && count > 0 {
        p.note(&FS_58, "an error");
        let text = b"mincWrite(): the volume has no voxels (FreeSurfer crashes here)";
        p.error_exit(codes::BAD_PARM, text)?;
        return Ok(codes::BAD_PARM);
    }
    let values = Numbers::of(p, m, fix);
    let range = limits(p, m, &values, fix);
    let mut all = names();
    let dims = if frames == 1 { 3 } else { 4 };
    all.truncate(dims);
    let mut session = Session::new();
    let cosines = [g.x, g.y, g.z].map(|a| a.map(f64::from));
    let sizes = [size[0], size[1], size[2], frames];
    let steps = [
        f64::from(g.xsize),
        f64::from(g.ysize),
        f64::from(g.zsize),
        1.0,
    ];
    let centre = g.c.map(f64::from);
    let status = with(p, &mut session, |s, c| {
        let made = Volume::create_volume(
            c,
            dims as i32,
            Some(&all),
            nc_type,
            signed,
            range[0],
            range[1],
        )?;
        let Some(mut v) = made else {
            return Ok(Status::Error);
        };
        v.set_sizes(&sizes[..dims]);
        v.set_separations(&steps[..dims]);
        for (k, cosine) in cosines.iter().enumerate() {
            v.set_direction_cosine(k as i32, cosine, c.dialect, c.streams)?;
        }
        let middle = [0, 1, 2, 3].map(|k| {
            if k < 3 {
                f64::from(sizes[k]) / 2.0
            } else {
                0.0
            }
        });
        v.set_translation(&middle[..dims], &centre, c.dialect, c.streams);
        v.alloc_volume_data(c);
        let [w, h, d] = size.map(|n| n.max(0) as usize);
        for f in 0..frames.max(0) as usize {
            for x in 0..w {
                for y in 0..h {
                    for z in 0..d {
                        let value = values.at(((f * d + z) * h + y) * w + x);
                        v.set_voxel_value(&[x, y, z, f][..dims], value);
                    }
                }
            }
        }
        output_volume(
            s,
            c,
            name,
            nc_type,
            signed,
            range[0],
            range[1],
            &mut v,
            Some(b""),
            None,
        )
    })?;
    if status != Status::Ok {
        p.put_out(b"ERROR: mincWrite: output_volume exited with 1\n");
        return Ok(1);
    }
    Ok(0)
}

/// The voxels as numbers, in the volume's order.
struct Numbers<'a> {
    kind: i32,
    bytes: &'a [u8],
    count: usize,
    /// FS-746: of 64-bit voxels, the columns whose first halves are read as rows of 32-bit ones.
    halves: Option<usize>,
}

impl<'a> Numbers<'a> {
    fn of(p: &mut Process, m: &'a Mri, fix: bool) -> Self {
        let bytes = m.voxels.as_deref().unwrap_or_default();
        let long = m.kind == types::LONG;
        if long {
            let (values, halves) = ("their values", "the rows' first halves");
            p.note(&FS_746, if fix { values } else { halves });
        }
        let size = match m.kind {
            types::UCHAR => 1,
            types::SHORT => 2,
            types::LONG => 8,
            _ => 4,
        };
        Numbers {
            kind: m.kind,
            bytes,
            count: bytes.len() / size,
            halves: (long && !fix).then_some(m.geom.width.max(1) as usize),
        }
    }

    fn word<const N: usize>(&self, k: usize) -> [u8; N] {
        self.bytes.as_chunks::<N>().0[k]
    }

    fn at(&self, k: usize) -> f64 {
        match self.kind {
            types::UCHAR => f64::from(self.bytes[k]),
            types::SHORT => f64::from(i16::from_le_bytes(self.word(k))),
            types::INT => f64::from(i32::from_le_bytes(self.word(k))),
            types::LONG => match self.halves {
                // (a row of 64-bit voxels is two rows long)
                Some(w) => f64::from(i32::from_le_bytes(self.word(k / w * 2 * w + k % w))),
                None => {
                    let v = i64::from_le_bytes(self.word(k));
                    v.clamp(i32::MIN.into(), i32::MAX.into()) as f64
                }
            },
            _ => f64::from(f32::from_le_bytes(self.word(k))),
        }
    }

    fn iter(&self) -> impl Iterator<Item = f64> + '_ {
        (0..self.count).map(|k| self.at(k))
    }
}

/// The least and the largest value.
fn limits(p: &mut Process, m: &Mri, values: &Numbers, fix: bool) -> [f64; 2] {
    let whole = matches!(m.kind, types::INT | types::LONG);
    let single = |v: f64| if whole && fix { v } else { f64::from(v as f32) };
    let Some(first) = values.iter().next() else {
        return [0.0; 2];
    };
    let mut first = single(first);
    if first.is_nan() {
        p.note(
            &FS_748,
            if fix {
                "the other values' range"
            } else {
                "no range"
            },
        );
        if fix {
            first = values.iter().find(|v| !v.is_nan()).unwrap_or(first);
        }
    }
    let mut ends = [first; 2];
    for v in values.iter() {
        let v = single(v);
        if v < ends[0] {
            ends[0] = v;
        }
        if v > ends[1] {
            ends[1] = v;
        }
    }
    let exact = values
        .iter()
        .fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], v| {
            [a.min(v), b.max(v)]
        });
    if whole && exact.map(|v| f64::from(v as f32)) != exact {
        p.note(
            &FS_747,
            if fix {
                "the values' own range"
            } else {
                "the range in single precision"
            },
        );
    }
    ends
}
