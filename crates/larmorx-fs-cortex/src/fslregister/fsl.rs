// SPDX-License-Identifier: Apache-2.0
//! FSL's programs as `fslregister`'s steps. With `reproduce` they are the ones that FreeSurfer's script starts, found on the `PATH` (FreeSurfer's
//! own copy of FLIRT, the user's FSL); by default they are larmorx's own FLIRT and BET, functions of this process, whatever is installed.

use std::path::PathBuf;
use std::process::{Command, Stdio};

use larmorx_core::defects;
use larmorx_fs_core::files::{Here, as_path, path_of};
use larmorx_fs_core::{Environment, Process};

/// Runs a program of FSL's (FreeSurfer's name of it first), both its streams together to `text`: its exit status.
pub(super) fn run(
    p: &mut Process,
    argv: &[Vec<u8>],
    env: &Environment,
    mut text: impl FnMut(&mut Process, &[u8]),
) -> i32 {
    let (tool, more): (_, &[&str]) = match &argv[0][..] {
        _ if p.mode().reproduce() => return started(p, argv, env, text),
        b"flirt.fsl" => ("flirt", &[]),
        b"bet.fsl" | b"bet" => ("bet", &[]),
        // (what FSL has in the place of its old `betfunc`)
        b"betfunc" => ("bet", &["-F"]),
        _ => return started(p, argv, env, text),
    };
    let string = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    let mut args: Vec<String> = argv[1..].iter().map(|a| string(a)).collect();
    args.extend(more.iter().map(|o| (*o).to_owned()));
    let mut vars: Vec<(String, String)> = env.iter().map(|(k, v)| (string(k), string(v))).collect();
    vars.retain(|(k, _)| k != defects::ENV);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = larmorx_fsl::cli::run_in(tool, &args, vars, None, &mut out, &mut err);
    text(p, &out);
    text(p, &err);
    status.map_or(1, i32::from)
}

/// A program of the user's by its name on the `PATH`.
pub(super) fn found(env: &Environment, name: &[u8]) -> Option<PathBuf> {
    let path = env.get("PATH").map(as_path).unwrap_or_default();
    std::env::split_paths(path.as_os_str())
        .map(|d| d.join(as_path(name)))
        .find(|f| f.is_file())
}

/// Starts it.
fn started(
    p: &mut Process,
    argv: &[Vec<u8>],
    env: &Environment,
    mut text: impl FnMut(&mut Process, &[u8]),
) -> i32 {
    let Some(program) = found(env, &argv[0]) else {
        text(p, &[&argv[0][..], b": Command not found.\n"].concat());
        return 1;
    };
    let mut command = Command::new(program);
    command.args(argv[1..].iter().map(|a| as_path(a)));
    command.env_clear().stdin(Stdio::null());
    command.envs(env.iter().map(|(k, v)| (as_path(k), as_path(v))));
    if let Some(folder) = Here::now().folder() {
        command.current_dir(folder);
    }
    let ended = (|| {
        let (mut said, pipe) = std::io::pipe()?;
        command.stdout(pipe.try_clone()?).stderr(pipe);
        let mut program = command.spawn()?;
        // (its ends of the pipe go with it)
        drop(command);
        let mut all = Vec::new();
        std::io::Read::read_to_end(&mut said, &mut all)?;
        Ok::<_, std::io::Error>((program.wait()?, all))
    })();
    match ended {
        Ok((status, said)) => {
            text(p, &said);
            status.code().unwrap_or(1)
        }
        Err(e) => {
            text(p, format!("{e}\n").as_bytes());
            1
        }
    }
}

/// The NIfTI file `name` (a volume of one frame that `mri_convert` made) with its columns stored the other way round, every voxel where it was in
/// space: what FSL's `fslswapdim -x y z` and `fslorient -swaporient` do to it together.
pub(super) fn turned(name: &[u8]) -> std::io::Result<()> {
    let path = path_of(name);
    let mut file = std::fs::read(&path)?;
    let bad = || std::io::Error::from(std::io::ErrorKind::InvalidData);
    turn(&mut file).ok_or_else(bad)?;
    std::fs::write(&path, file)
}

/// The fields of a NIfTI header that this needs, by their first byte.
mod field {
    pub const DIMS: usize = 40;
    pub const BITS: usize = 72;
    pub const SIZES: usize = 76;
    pub const DATA: usize = 108;
    pub const CODES: [usize; 2] = [252, 254];
    /// The quaternion's last three parts and its shift.
    pub const QUATERNION: usize = 256;
    pub const ROWS: usize = 280;
    pub const END: usize = 348;
}

fn turn(file: &mut [u8]) -> Option<()> {
    let head: [u8; field::END] = file.get(..field::END)?.try_into().ok()?;
    let whole = |at: usize| usize::try_from(i16::from_le_bytes([head[at], head[at + 1]])).ok();
    let real = |at: usize| f32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
    let (columns, bytes) = (whole(field::DIMS + 2)?, whole(field::BITS)? / 8);
    if columns == 0 || bytes == 0 {
        return None;
    }
    for row in file
        .get_mut(real(field::DATA) as usize..)?
        .chunks_exact_mut(columns * bytes)
    {
        for i in 0..columns / 2 {
            let (first, last) = (i * bytes, (columns - 1 - i) * bytes);
            let (before, after) = row.split_at_mut(last);
            before[first..first + bytes].swap_with_slice(&mut after[..bytes]);
        }
    }
    let far = (columns - 1) as f32;
    let mut put = |at: usize, v: f32| file[at..at + 4].copy_from_slice(&v.to_le_bytes());
    if whole(field::CODES[1])? > 0 {
        for row in (0..3).map(|k| field::ROWS + 16 * k) {
            put(row, -real(row));
            put(row + 12, real(row + 12) + real(row) * far);
        }
    }
    if whole(field::CODES[0])? > 0 {
        let [b, c, d] = [0, 4, 8].map(|k| f64::from(real(field::QUATERNION + k)));
        let a = (1.0 - (b * b + c * c + d * d)).max(0.0).sqrt();
        // (the first column of the rotation: the direction of the columns)
        let way = [
            a * a + b * b - c * c - d * d,
            2.0 * (b * c + a * d),
            2.0 * (b * d - a * c),
        ];
        // half a turn about the rows, and the slices the other way
        let sign = if c > 0.0 { -1.0 } else { 1.0 };
        for (k, v) in [-d, a, b].into_iter().enumerate() {
            put(field::QUATERNION + 4 * k, (sign * v) as f32);
        }
        for (k, v) in way.into_iter().enumerate() {
            let at = field::QUATERNION + 12 + 4 * k;
            put(
                at,
                (f64::from(real(at)) + v * f64::from(real(field::SIZES + 4) * far)) as f32,
            );
        }
        put(
            field::SIZES,
            if real(field::SIZES) < 0.0 { 1.0 } else { -1.0 },
        );
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::{field, turn};

    /// A file of 3 by 2 by 1 voxels of two bytes, turned in space by both of its transforms.
    fn made() -> Vec<u8> {
        let mut f = vec![0; 352 + 12];
        for (k, v) in [3i16, 3, 2, 1, 1].into_iter().enumerate() {
            f[field::DIMS + 2 * k..][..2].copy_from_slice(&v.to_le_bytes());
        }
        f[field::BITS] = 16;
        for at in field::CODES {
            f[at] = 1;
        }
        let mut put = |at: usize, v: f32| f[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(field::DATA, 352.0);
        for (k, v) in [1.0, 2.0, 3.0, 4.0].into_iter().enumerate() {
            put(field::SIZES + 4 * k, v);
        }
        let (b, c, d) = (0.1f64, 0.3, -0.2);
        let a = (1.0 - (b * b + c * c + d * d)).sqrt();
        let rotation = [
            [
                a * a + b * b - c * c - d * d,
                2.0 * (b * c - a * d),
                2.0 * (b * d + a * c),
                10.0,
            ],
            [
                2.0 * (b * c + a * d),
                a * a + c * c - b * b - d * d,
                2.0 * (c * d - a * b),
                -20.0,
            ],
            [
                2.0 * (b * d - a * c),
                2.0 * (c * d + a * b),
                a * a + d * d - b * b - c * c,
                30.0,
            ],
        ];
        for (k, v) in [b, c, d, 10.0, -20.0, 30.0].into_iter().enumerate() {
            put(field::QUATERNION + 4 * k, v as f32);
        }
        for (r, row) in rotation.iter().enumerate() {
            for (k, v) in row.iter().zip([2.0, 3.0, 4.0, 1.0]).enumerate() {
                put(field::ROWS + 16 * r + 4 * k, (v.0 * v.1) as f32);
            }
        }
        for k in 0..6 {
            f[352 + 2 * k] = k as u8;
        }
        f
    }

    /// Where a voxel is by either transform.
    fn places(f: &[u8], voxel: [f64; 3]) -> [[f64; 3]; 2] {
        let real = |at: usize| f64::from(f32::from_le_bytes(f[at..at + 4].try_into().unwrap()));
        let [b, c, d] = [0, 4, 8].map(|k| real(field::QUATERNION + k));
        let a = (1.0 - (b * b + c * c + d * d)).max(0.0).sqrt();
        let r = [
            [
                a * a + b * b - c * c - d * d,
                2.0 * (b * c - a * d),
                2.0 * (b * d + a * c),
            ],
            [
                2.0 * (b * c + a * d),
                a * a + c * c - b * b - d * d,
                2.0 * (c * d - a * b),
            ],
            [
                2.0 * (b * d - a * c),
                2.0 * (c * d + a * b),
                a * a + d * d - b * b - c * c,
            ],
        ];
        let v = [0, 1, 2].map(|k| voxel[k] * real(field::SIZES + 4 + 4 * k));
        let v = [v[0], v[1], v[2] * real(field::SIZES)];
        let by = [0, 1, 2].map(|k| {
            r[k].iter().zip(v).map(|(m, v)| m * v).sum::<f64>()
                + real(field::QUATERNION + 12 + 4 * k)
        });
        let rows = [0, 1, 2].map(|k| {
            let at = field::ROWS + 16 * k;
            (0..3).map(|j| real(at + 4 * j) * voxel[j]).sum::<f64>() + real(at + 12)
        });
        [by, rows]
    }

    #[test]
    fn a_turned_volume_stays_in_its_place() {
        let (before, mut after) = (made(), made());
        turn(&mut after).unwrap();
        for (j, i) in (0..2).flat_map(|j| (0..3).map(move |i| (j, i))) {
            let value = |f: &[u8], i: usize| f[352 + 2 * (3 * j + i)];
            assert_eq!(value(&after, 2 - i), value(&before, i));
            let was = places(&before, [i as f64, j as f64, 0.0]);
            let is = places(&after, [(2 - i) as f64, j as f64, 0.0]);
            for (x, y) in was.iter().flatten().zip(is.iter().flatten()) {
                assert!((x - y).abs() < 1e-4, "{was:?} {is:?}");
            }
        }
        turn(&mut after).unwrap();
        let near = |k: usize| (i32::from(after[k]) - i32::from(before[k])).abs() < 3;
        assert!((352..after.len()).all(|k| after[k] == before[k]) && near(field::DIMS));
    }
}
