// SPDX-License-Identifier: Apache-2.0
//! `-restart <file>` (`specs/recon-all.md` §9a and black-box runs of the script): the state after the atlas' labels, kept in a file and taken from it, so
//! that the steps after them can be tried again and again.

use larmorx_core::defects::{FS_2455, FS_2456, FS_2457};
use larmorx_fs_core::Stop;
use larmorx_fs_core::files::path_of;

use crate::archive;
use crate::stage::{Stage, To};
use crate::system::whole;
use crate::words::text;

/// A line of the script's with its row of arrows.
fn marked(line: &[&[u8]], arrows: usize) -> Vec<u8> {
    text![line.concat(), b"<".repeat(arrows)]
}

impl Stage<'_> {
    /// The file, and whether it is there: a name that is not whole is looked for from the subject's folder and written where the script stands (FS-1818).
    fn restart_file(&self) -> Option<(Vec<u8>, bool)> {
        let name = self.o.restart.clone()?;
        let there = path_of(&self.at_or_whole(&name)).exists();
        Some((name, there))
    }

    fn at_or_whole(&self, name: &[u8]) -> Vec<u8> {
        if whole(name) {
            name.to_vec()
        } else {
            text![self.own, b"/", name]
        }
    }

    /// Whether the call goes on from a file: then all that comes before the place is left out.
    pub fn restarts(&mut self) -> bool {
        let Some((name, there)) = self.restart_file() else {
            return false;
        };
        self.restart = Some(name.clone());
        self.restarted = there;
        if there {
            let line = marked(&[b"Restart file ", &name, b" exists "], 58);
            self.say(To::OUT, line);
        }
        there
    }

    /// The place itself, after the atlas' labels: the file is written, or unpacked in `mri`.
    pub fn restart_place(&mut self) -> Result<(), Stop> {
        let Some(name) = self.restart.clone() else {
            return Ok(());
        };
        self.settle()?;
        let reproduce = self.mode().reproduce();
        if !self.folder.ends_with(b"/mri") && !self.restarted {
            let told = if reproduce {
                "the folder of the last step"
            } else {
                "the folder mri"
            };
            self.p.note(&FS_2455, told);
        }
        if !reproduce {
            self.enter("mri");
        } else if path_of(&self.here(&name)).exists() {
            // (the folder mri of the one the script stands in)
            self.folder.extend_from_slice(b"/mri");
            let _ = std::fs::create_dir_all(path_of(&self.folder));
        }
        let there = path_of(&self.here(&name)).exists();
        let folder = self.folder.clone();
        let line = marked(&[b"Restart: Label  ", &folder, b" "], 51);
        self.say(To::OUT, line);
        let line = if there {
            marked(&[b"Restart using ", &name, b"  "], 43)
        } else {
            marked(&[b"Create Restart File ", &name, b" "], 38)
        };
        self.say(To::OUT, line);
        if self.o.dry {
            let told = if reproduce {
                "done all the same"
            } else {
                "told"
            };
            self.p.note(&FS_2457, told);
            if !reproduce {
                return Ok(());
            }
        }
        let file = path_of(&self.here(&name));
        let folder = path_of(&folder);
        let mut names = Vec::new();
        let mut tell = |n: &[u8]| names.extend(text![n, b"\n"]);
        let done = if there {
            archive::read(&file, &folder, &mut tell)
        } else {
            archive::write(&folder, &file, &mut tell)
        };
        self.put(To::OUT, &names);
        let Err(why) = done else {
            return Ok(());
        };
        let line = text![
            b"larmorx: recon-all -restart ",
            name,
            b": ",
            why.to_string()
        ];
        self.p.put_err(&text![line, b"\n"]);
        if !there {
            // (the run itself lacks nothing)
            return Ok(());
        }
        self.p.note(
            &FS_2457,
            if reproduce {
                "passed over"
            } else {
                "the error exit"
            },
        );
        if reproduce {
            Ok(())
        } else {
            Err(self.failed())
        }
    }

    /// FreeSurfer's script ends at the first table of `mri_segstats` when it went on from a file (FS-2456).
    pub fn restart_table(&mut self) -> Result<(), Stop> {
        if !self.restarted {
            return Ok(());
        }
        let reproduce = self.mode().reproduce();
        let told = if reproduce {
            "the shell's end"
        } else {
            "the table is made"
        };
        self.p.note(&FS_2456, told);
        if !reproduce {
            return Ok(());
        }
        self.settle()?;
        self.p.put_err(b"synthsegtiv: Undefined variable.\n");
        Err(Stop::Exit(1))
    }
}
