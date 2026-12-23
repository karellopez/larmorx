// SPDX-License-Identifier: Apache-2.0
//! What FreeSurfer's two programs around ITK's filters share (`specs/AntsN4BiasFieldCorrectionFs.md`,
//! `specs/AntsDenoiseImageFs.md`): a volume's frame as an ITK image, and ITK's exceptions, which
//! FreeSurfer does not catch (FS-1330).

use larmorx_core::defects::FS_1330;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::mri::geom::VolGeom;
use larmorx_fs_core::{Process, Stop};
use larmorx_image::ItkGrid;

/// The status of a program that an uncaught exception ends.
const ABORTED: i32 = 134;
/// The official build's folders of ITK's headers and of its source.
pub const HEADERS: &str = "/usr/pubsw/packages/itk/4.13.2_ubuntu20/include/ITK-4.13/";
pub const SOURCE: &str = "/home/rd521/4.13.2_ubuntu20/itk/4.13.2/src/ITK/Modules/Core/Common/src/";

/// An exception of ITK's.
#[derive(Clone, Debug)]
pub struct Exception {
    /// Its C++ type, and the place in the official build's source that throws it.
    pub kind: &'static str,
    pub place: String,
    /// The class that throws it; none where the message does not say.
    pub class: Option<&'static str>,
    pub description: String,
}

impl Exception {
    /// `itkExceptionMacro`'s, thrown by an object of `class`.
    pub fn of(class: &'static str, place: String, description: String) -> Self {
        Self {
            kind: "itk::ExceptionObject",
            place,
            class: Some(class),
            description,
        }
    }

    /// FS-1330: a clear error by default, FreeSurfer's abort with `reproduce`.
    pub fn end(self, p: &mut Process) -> Stop {
        if p.mode().fix() {
            p.note(&FS_1330, "an error, exit status 1");
            let who = self.class.map_or("ITK".into(), |c| format!("ITK's {c}"));
            let text = format!("{who}: {}", self.description);
            return p.fatal(1, text.as_bytes()).err().unwrap_or(Stop::Exit(1));
        }
        p.note(&FS_1330, "FreeSurfer's abort");
        // (the object's address, which changes from run to run)
        let who = self
            .class
            .map_or(String::new(), |c| format!("itk::ERROR: {c}(0x0): "));
        let text = format!(
            "terminate called after throwing an instance of '{}'\n  what():  {}:\n{who}{}\n",
            self.kind, self.place, self.description
        );
        p.put_err(text.as_bytes());
        Stop::Exit(ABORTED)
    }
}

/// Numbers as ITK prints a vector's: `[a, b, c]`.
pub fn list(format: &[u8], v: &[f64]) -> String {
    let words: Vec<String> = v
        .iter()
        .map(|&x| String::from_utf8_lossy(&sprintf_f64(format, x)).into_owned())
        .collect();
    format!("[{}]", words.join(", "))
}

/// ITK's refusal of an image whose spacing holds a 0.
pub fn no_spacing(spacing: &[f64]) -> Exception {
    let text = "A spacing of 0 is not allowed: Spacing is ";
    let place = format!("{HEADERS}itkImageBase.hxx:200");
    Exception::of("Image", place, text.to_owned() + &list(b"%g", spacing))
}

/// The grid of the ITK image made of a volume: its voxels' sizes, no orientation, no origin.
pub fn grid(g: &VolGeom) -> Result<ItkGrid, Exception> {
    let size = [g.width, g.height, g.depth].map(|n| n.max(0) as usize);
    let spacing = [g.xsize, g.ysize, g.zsize].map(f64::from);
    if spacing.contains(&0.0) {
        return Err(no_spacing(&spacing));
    }
    let direction = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|r| r.to_vec());
    Ok(ItkGrid::new(&size, &spacing, &[0.0; 3], &direction))
}
