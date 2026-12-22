// SPDX-License-Identifier: Apache-2.0
//! The tissue-type schemas (§72): `TissueTypeSchema`, `TissueTypeSchemaDefault` and
//! `TissueTypeSchemaDefaultHead`: a colour table's structures given their tissue classes. FS-416 (no
//! default table), FS-419 (the classes' float colours, kept).

use crate::maths::Returned;
use crate::mri::ColorTable;
use crate::process::{Process, Stop};
use crate::strings::c_str;

/// The classes in their places (the last one the head schema's).
const CLASSES: [(&[u8], [i32; 3]); 6] = [
    (b"unknown", [0, 0, 0]),
    (b"cortex", [205, 62, 78]),
    (b"subcort_gm", [230, 148, 34]),
    (b"wm", [0, 255, 0]),
    (b"csf", [120, 18, 134]),
    (b"head", [150, 150, 200]),
];

const CORTEX: i32 = 1;
const SUBCORTICAL: i32 = 2;
const WHITE: i32 = 3;
const FLUID: i32 = 4;
const HEAD: i32 = 5;

/// A structure's class (-1: none) in the default or the head schema.
pub fn tissue_class(structure: i32, head: bool) -> i32 {
    match structure {
        0 => 0,
        3 | 42 => CORTEX,
        8 | 47 | 17 | 53 | 18 | 54 | 13 | 52 | 10 | 49 | 51 | 12 | 50 | 11 | 26 | 58 | 28 | 60
        | 16 | 126 | 174 | 29 | 61 | 80 => SUBCORTICAL,
        172 | 179 | 267 | 819 | 820 | 843 | 844 | 865 | 866 | 869 | 870 if head => SUBCORTICAL,
        2 | 41 | 7 | 46 | 690 | 691 | 77 | 78 | 79 | 85 | 930 | 192 | 251..=255 | 34 | 66 => WHITE,
        821 | 822 | 853 if head => WHITE,
        14 | 15 | 24 | 257 | 4 | 43 | 5 | 44 | 31 | 63 | 72 | 30 | 62 | 914 => FLUID,
        75 | 76 if head => FLUID,
        258
        | 165
        | 259
        | 118..=124
        | 127
        | 129..=135
        | 143..=145
        | 167
        | 262..=264
        | 902
        | 907..=909
        | 911
        | 915
        | 916
            if head =>
        {
            HEAD
        }
        1000..=1035 | 2000..=2035 => CORTEX,
        3000..=3035 | 4000..=4035 => WHITE,
        3201..=3207 | 4201..=4207 if head => WHITE,
        1100..=1181 | 2100..=2181 => CORTEX,
        3100..=3181 | 4100..=4181 => WHITE,
        5001 | 5002 => WHITE,
        11100..=11300 | 12100..=12300 => CORTEX,
        _ => -1,
    }
}

impl Process {
    /// `TissueTypeSchema(table, schema)` (§72): the table given its classes ([`Returned::Output`]),
    /// the default table when none is given ([`Returned::New`]), or nothing after its message.
    pub fn tissue_type_schema(
        &mut self,
        ct: Option<&mut ColorTable>,
        schema: &[u8],
    ) -> Result<Returned<ColorTable>, Stop> {
        let schema = c_str(schema);
        match schema {
            b"default-jan-2014" => self.tissue_type_schema_default(ct),
            b"default-jan-2014+head" | b"default-apr-2019+head" => {
                self.tissue_type_schema_default_head(ct)
            }
            _ => {
                let mut m = b"ERROR: tissue type schema ".to_vec();
                m.extend_from_slice(schema);
                m.extend_from_slice(b" unrecognized\n");
                self.put_out(&m);
                Ok(Returned::Nothing)
            }
        }
    }

    /// `TissueTypeSchemaDefault(table)` (§72).
    pub fn tissue_type_schema_default(
        &mut self,
        ct: Option<&mut ColorTable>,
    ) -> Result<Returned<ColorTable>, Stop> {
        self.apply_schema(ct, b"default-jan-2014", false)
    }

    /// `TissueTypeSchemaDefaultHead(table)` (§72).
    pub fn tissue_type_schema_default_head(
        &mut self,
        ct: Option<&mut ColorTable>,
    ) -> Result<Returned<ColorTable>, Stop> {
        self.put_out(b"Entering TissueTypeSchemaDefaultHead()\n");
        self.apply_schema(ct, b"default-apr-2019+head", true)
    }

    fn apply_schema(
        &mut self,
        ct: Option<&mut ColorTable>,
        schema: &[u8],
        head: bool,
    ) -> Result<Returned<ColorTable>, Stop> {
        let mut own = None;
        let given = ct.is_some();
        let ct = match ct {
            Some(ct) => ct,
            None => match self.ctab_read_default() {
                Some(t) => own.insert(t),
                None => return Ok(Returned::Nothing),
            },
        };
        ct.schema = schema.to_vec();
        if head {
            let mut m = b"schema ".to_vec();
            m.extend_from_slice(schema);
            m.push(b'\n');
            self.put_out(&m);
        }
        let classes = &CLASSES[..if head { 6 } else { 5 }];
        let mut tissue = self.ctab_alloc(classes.len() as i32)?;
        if let Some(t) = &mut tissue {
            for (e, (name, rgb)) in t.entries.iter_mut().flatten().zip(classes) {
                e.name = name.to_vec();
                // the float colours stay the drawn ones (FS-419)
                e.rgbai[..3].copy_from_slice(rgb);
            }
        }
        ct.tissue = tissue.map(Box::new);
        for (n, e) in ct.entries.iter_mut().enumerate() {
            if let Some(e) = e {
                e.tissue_type = tissue_class(n as i32, head);
            }
        }
        Ok(match own {
            Some(t) => Returned::New(t),
            None if given => Returned::Output,
            None => Returned::Nothing,
        })
    }
}
