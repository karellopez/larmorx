// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A DICOM series that gives several images: the echoes, phases or scales of one enhanced file, or
//! files kept apart by `--dcm2niix-no-ForceStackSameSeries`.
//!
//! FreeSurfer applies the options to the last image and then writes all of them as they were read
//! (FS-2103), the last one from memory it may have freed. larmorx converts each one by itself, as a
//! call of its own would, under the output's name with the image's ending before the extension
//! (FS-2104).

use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};

use larmorx_core::defects::{FS_2103, FS_2104};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{Fatal, NO_ERROR};
use larmorx_freesurfer_core::pathsep;
use larmorx_freesurfer_io::identify::mri_identify;
use larmorx_freesurfer_io::mriio::{mri_write, mri_write_type, name_of_several};
use larmorx_freesurfer_mri::mri::{MGZ_INTENT_UNKNOWN, Mri};

use super::main::{Input, process};
use super::options::{Options, Run};

/// What of a volume its file tells: a change shows in it.
pub(super) fn state(m: &Mri) -> u64 {
    let mut h = DefaultHasher::new();
    m.chunk.hash(&mut h);
    let numbers = (m.nframes, m.mtype, m.tr, m.te, m.ti, m.flip_angle);
    format!("{:?} {numbers:?}", m.vg).hash(&mut h);
    h.finish()
}

/// Converts every image of the series: `earlier` and the last one, `input`'s.
pub(super) fn each(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    input: Input,
    earlier: Vec<Option<Mri>>,
) -> Result<(), Fatal> {
    let Input {
        mri,
        mri_in_like,
        in_volume_type,
        resample_type_val,
        no_scale_flag,
        ..
    } = input;
    let images: Vec<Mri> = earlier.into_iter().flatten().chain([mri]).collect();
    let endings: Vec<&str> = images.iter().map(|m| m.fname_post_fixes.as_str()).collect();
    let names = names(&o.out_name, &endings);
    let theirs = |n: usize| name_of_several(&o.out_name, n, &images[n]);
    if (0..images.len()).any(|n| theirs(n) != names[n]) && o.no_write_flag == 0 {
        g.notices
            .add(&FS_2104, format!("the images are {}", names.join(", ")));
    }
    // What FreeSurfer writes of the last one only, or not at all.
    let others = [
        o.force_out_type_flag,
        o.split_frames,
        o.ascii_flag,
        o.out_stat_table_flag,
    ];
    if others.iter().any(|&f| f != 0) {
        g.notices
            .add(&FS_2103, format!("{} images, each written", images.len()));
    }
    for (mri, name) in images.into_iter().zip(names) {
        let own = Options {
            out_name: name,
            ..o.clone()
        };
        let input = Input {
            as_read: Some(state(&mri)),
            mri,
            mri_in_like,
            in_volume_type,
            resample_type_val,
            no_scale_flag,
        };
        match process(g, r, own, input, Vec::new()) {
            Ok(()) | Err(Fatal::Exit(0)) => {}
            end => return end,
        }
    }
    Err(Fatal::Exit(0))
}

/// The files of several images: the ending before the extension (`.gz` with what stands before it),
/// equal names numbered.
fn names(out: &str, endings: &[&str]) -> Vec<String> {
    let at = pathsep::rfind_sep_str(out).map_or(0, |at| at + 1);
    let (folder, file) = out.split_at(at);
    let plain = file.strip_suffix(".gz").unwrap_or(file);
    let dot = plain.rfind('.').unwrap_or(plain.len());
    let (stem, extension) = file.split_at(dot);
    let mut taken = HashSet::new();
    let one = |ending: &&str| {
        let mut name = format!("{folder}{stem}{ending}{extension}");
        let mut n = 1;
        while !taken.insert(name.clone()) {
            n += 1;
            name = format!("{folder}{stem}{ending}_{n}{extension}");
        }
        name
    };
    endings.iter().map(one).collect()
}

/// `MRIwrite(mri, out_name, &mri_vector)` with several images, as FreeSurfer writes them: as they were
/// read; `last` is `None` where it was freed since.
pub(super) fn write_as_read(
    g: &mut Globals,
    r: &mut Run,
    out_name: &str,
    earlier: Vec<Option<Mri>>,
    last: Option<&mut Mri>,
) -> Result<i32, Fatal> {
    let kind = mri_identify(g, r.dir, r.env, r.out, r.err, out_name)?;
    let mut earlier = earlier;
    if kind < 0
        && let Some(m) = earlier.iter_mut().flatten().next()
    {
        // (the name's kind is asked for first: the same end for any volume)
        return mri_write(
            g,
            r.out,
            r.err,
            r.env,
            r.dir,
            m,
            out_name,
            None,
            MGZ_INTENT_UNKNOWN,
        );
    }
    let mut status = NO_ERROR;
    let all = earlier.iter_mut().map(Option::as_mut).chain([last]);
    for (n, m) in all.enumerate() {
        let Some(m) = m else {
            g.notices.add(
                &FS_2103,
                "an image of the series that FreeSurfer has freed, or never had, when it writes it",
            );
            return Err(Fatal::Exit(139));
        };
        let name = name_of_several(out_name, n, m);
        let intent = MGZ_INTENT_UNKNOWN;
        status = mri_write_type(g, r.out, r.err, r.env, r.dir, m, &name, kind, intent)?;
    }
    Ok(status)
}

#[cfg(test)]
mod tests {
    use super::names;

    #[test]
    fn endings_go_before_the_extension() {
        for (out, want) in [
            ("a/o.mgz", ["a/o_e1.mgz", "a/o_e2.mgz", "a/o_e1_2.mgz"]),
            ("o.nii.gz", ["o_e1.nii.gz", "o_e2.nii.gz", "o_e1_2.nii.gz"]),
            ("a.gz.d/o", ["a.gz.d/o_e1", "a.gz.d/o_e2", "a.gz.d/o_e1_2"]),
        ] {
            assert_eq!(names(out, &["_e1", "_e2", "_e1"]), want);
        }
        assert_eq!(names("o.mgz", &["", "_ph"]), ["o.mgz", "o_ph.mgz"]);
    }
}
