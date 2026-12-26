// SPDX-License-Identifier: Apache-2.0
//! What the program writes: the settings, the summary, the text files and the values per vertex (spec §1, §7, §8).

use larmorx_core::defects::{FS_1929, FS_1930};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::io::CFile;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::{Process, Stop};

use super::options::{Name, Options, lossy};
use super::points::NAMES;

/// Text built piece by piece.
#[derive(Default)]
pub(crate) struct Text(pub Vec<u8>);

impl Text {
    /// Numbers, each by C's format.
    pub fn numbers(mut self, format: &[u8], v: &[f64]) -> Text {
        for &x in v {
            self.0.extend_from_slice(&sprintf_f64(format, x));
        }
        self
    }

    pub fn words(mut self, w: impl AsRef<[u8]>) -> Text {
        self.0.extend_from_slice(w.as_ref());
        self
    }

    /// A matrix as FreeSurfer prints it.
    pub fn matrix(mut self, m: &Matrix) -> Text {
        for r in 1..=4 {
            for c in 1..=4 {
                self.0
                    .extend_from_slice(&sprintf_f64(b"% 2.5f", f64::from(m.at(r, c))));
                self.0.extend_from_slice(if c < 4 { b"  " } else { b";\n" });
            }
        }
        self
    }
}

pub(crate) fn text() -> Text {
    Text::default()
}

/// A text file the program writes: what is written waits for [`File::flush`], as the C library's does, and is lost in a crash.
pub(crate) struct File {
    to: CFile,
    pending: Vec<u8>,
}

/// Opens a text file; one that cannot be opened ends the program (FS-1929).
pub(crate) fn create(p: &mut Process, name: &[u8]) -> Result<File, Stop> {
    match CFile::open(name, b"w") {
        Ok(to) => Ok(File {
            to,
            pending: Vec::new(),
        }),
        Err(_) if p.mode().reproduce() => {
            p.note(&FS_1929, "FreeSurfer's crash");
            Err(super::CRASHED)
        }
        Err(_) => {
            p.note(&FS_1929, "an error");
            p.put_err(&[b"ERROR: could not open ", name, b" for writing\n"].concat());
            Err(Stop::Exit(1))
        }
    }
}

impl File {
    pub fn write(&mut self, b: &[u8]) {
        self.pending.extend_from_slice(b);
    }

    pub fn flush(&mut self) {
        self.to.write_bytes(&self.pending);
        self.pending.clear();
    }
}

/// A whole text file.
pub(crate) fn save(p: &mut Process, name: &Name, t: Text) -> Result<(), Stop> {
    if let Some(n) = name {
        let mut f = create(p, n)?;
        f.write(&t.0);
        f.flush();
    }
    Ok(())
}

/// A file that could not be written (FS-1930).
pub(crate) fn unwritten(p: &mut Process, name: &[u8]) -> Result<(), Stop> {
    let what = format!("{} could not be written", lossy(name));
    p.note(&FS_1930, what);
    if p.mode().reproduce() {
        return Ok(());
    }
    Err(Stop::Exit(1))
}

fn or_null(n: &Name) -> &[u8] {
    n.as_deref().unwrap_or(b"(null)")
}

/// The settings, from the version to `Input reg` and its matrix.
pub(crate) fn settings(p: &mut Process, o: &Options, argv: &[Vec<u8>], turns: [f64; 3]) -> Text {
    let on = |b: bool| i32::from(b).to_string();
    let mut t = text().words(b"8.2.0\n");
    let line = |t: Text, name: &str, v: &[u8]| t.words(name).words(v).words(b"\n");
    t = line(t, "setenv SUBJECTS_DIR ", or_null(&o.subjects));
    let folder = std::env::current_dir().unwrap_or_default();
    t = line(
        t,
        "cd ",
        &larmorx_fs_core::env::os_bytes(folder.as_os_str()),
    );
    for a in argv {
        t = t.words(a).words(b" ");
    }
    t = t.words(b"\n");
    let host = larmorx_fs_core::system::host_name().unwrap_or_default();
    let system = match std::env::consts::OS {
        "linux" => "Linux",
        "macos" => "Darwin",
        other => other,
    };
    t = line(t, "sysname  ", system.as_bytes());
    t = line(t, "hostname ", &host);
    t = line(t, "machine  ", std::env::consts::ARCH.as_bytes());
    t = line(t, "user     ", &p.user_name());
    t = line(t, "movvol ", or_null(&o.mov));
    t = line(t, "regfile ", or_null(&o.start_name));
    t = line(t, "subject ", or_null(&o.subject));
    t = line(t, "dof ", o.parameters.to_string().as_bytes());
    t = line(t, "outregfile ", or_null(&o.out_reg));
    if let Some(out) = &o.out {
        t = line(t, "outfile ", out);
    }
    t = line(t, "UseMask ", on(o.mask).as_bytes());
    t = line(t, "UseLH ", on(o.sides[0]).as_bytes());
    t = line(t, "UseRH ", on(o.sides[1]).as_bytes());
    t = line(t, "nsubsamp ", o.every.to_string().as_bytes());
    t = line(t, "PenaltySign  ", o.form.shown().to_string().as_bytes());
    t = t.numbers(b"PenaltySlope %f\n", &[o.slope]);
    t = t.numbers(b"PenaltyCenter %f\n", &[o.centre]);
    t = line(t, "surfname ", or_null(&o.surface));
    for (r, what) in [(&o.cortex, "GM"), (&o.white, "WM")] {
        t = t.words(what).words(b"Proj");
        t = if r.part {
            t.numbers(b"Frac %f\n", &[r.fraction])
        } else {
            t.numbers(b"Abs %f\n", &[r.distance])
        };
    }
    t = t.words(b"lhcostfile (null)\nrhcostfile (null)\ninterp  ");
    t = t.words(&o.interp_name);
    t = t.words(format!(" ({})\n", o.interp));
    t = t.words(format!("frame  {}\n", o.frame));
    t = t.numbers(b"TolPowell %f\n", &[o.tolerance]);
    t = t.words(format!("nMaxItersPowell {}\nn1dmin  {}\n", o.most, o.least));
    if o.interp == super::options::SINC {
        t = t.words(format!("sinc hw  {}\n", o.interp_width));
    }
    t = t.words(format!("Profile   {}\nGdiag_no  -1\n", on(o.profile)));
    t = t
        .words(format!("AddNoise  {} (", on(o.noise.is_some())))
        .numbers(b"%g)\n", &[o.noise.unwrap_or(0.0)]);
    t = t.words(format!("SynthSeed {}\n", o.seed));
    t = t.numbers(b"TransRandMax %f\n", &[o.random_shift]);
    t = t.numbers(b"RotRandMax %f\n", &[o.random_rotation]);
    t = t.words(b"Translations").numbers(b" %f", &o.shift);
    t = t.words(b"\nRotations  ").numbers(b" %f", &turns);
    t.words(b"\n")
}

/// The volumes of one number per vertex: `<stem>.lh.mgh`, `<stem>.rh.mgh`.
pub(crate) fn value_volume(p: &mut Process, mov: &Mri, v: &[f32]) -> Result<Mri, Stop> {
    let mut m = p.mri_alloc(v.len() as i32, 1, 1, types::FLOAT, 1, true)?;
    p.mri_copy_header(mov, Some(&mut m))?;
    (m.geom.xsize, m.geom.ysize, m.geom.zsize) = (1.0, 1.0, 1.0);
    if let Some(to) = m.voxels.as_mut() {
        for (to, v) in to.as_chunks_mut::<4>().0.iter_mut().zip(v) {
            *to = v.to_le_bytes();
        }
    }
    Ok(m)
}

/// Writes one of them after its line.
pub(crate) fn save_values(
    p: &mut Process,
    stem: &[u8],
    side: usize,
    what: &str,
    mov: &Mri,
    v: &[f32],
) -> Result<(), Stop> {
    let name = [stem, format!(".{}.mgh", NAMES[side]).as_bytes()].concat();
    let line = format!("Writing {} {what} to ", NAMES[side]);
    p.put_out(&[line.as_bytes(), &name, b"\n"].concat());
    let mut m = value_volume(p, mov, v)?;
    if p.mri_write(&mut m, &name, 0)? != 0 {
        unwritten(p, &name)?;
    }
    Ok(())
}
