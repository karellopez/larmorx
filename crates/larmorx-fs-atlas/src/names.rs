// SPDX-License-Identifier: Apache-2.0
//! The label names the program prints (spec §3.6's label intensities, §4.9's lines, `-INSERT`):
//! FreeSurfer's CMA list, spelled with underscores.
//!
//! The names marked "observed" were read from the official program's outputs (the recorded heads'
//! `talairach.label_intensities.txt` and logs); the others follow FreeSurfer's colour table with
//! `_` for `-` and are an open item for the spec writer (the list is not in the specs yet). Labels
//! the list does not name print an empty name (observed for 9, 48, 75, 76, 186, 187).

/// Labels 0 to 87; `None` marks a label the list does not name.
const NAMES: [Option<&str>; 88] = [
    Some("Unknown"),                       // 0 observed
    Some("Left_Cerebral_Exterior"),        // 1 observed
    Some("Left_Cerebral_White_Matter"),    // 2 observed
    Some("Left_Cerebral_Cortex"),          // 3 observed
    Some("Left_Lateral_Ventricle"),        // 4 observed
    Some("Left_Inf_Lat_Vent"),             // 5 observed
    Some("Left_Cerebellum_Exterior"),      // 6
    Some("Left_Cerebellum_White_Matter"),  // 7 observed
    Some("Left_Cerebellum_Cortex"),        // 8 observed
    None,                                  // 9 observed (empty)
    Some("Left_Thalamus"),                 // 10 observed
    Some("Left_Caudate"),                  // 11 observed
    Some("Left_Putamen"),                  // 12 observed
    Some("Left_Pallidum"),                 // 13 observed
    Some("Third_Ventricle"),               // 14 observed
    Some("Fourth_Ventricle"),              // 15 observed
    Some("Brain_Stem"),                    // 16 observed
    Some("Left_Hippocampus"),              // 17 observed
    Some("Left_Amygdala"),                 // 18 observed
    Some("Left_Insula"),                   // 19
    Some("Left_Operculum"),                // 20
    Some("Line_1"),                        // 21
    Some("Line_2"),                        // 22
    Some("Line_3"),                        // 23
    Some("CSF"),                           // 24 observed
    Some("Left_Lesion"),                   // 25
    Some("Left_Accumbens_area"),           // 26 observed
    Some("Left_Substancia_Nigra"),         // 27
    Some("Left_VentralDC"),                // 28 observed
    Some("Left_undetermined"),             // 29 observed
    Some("Left_vessel"),                   // 30 observed
    Some("Left_choroid_plexus"),           // 31 observed
    Some("Left_F3orb"),                    // 32
    Some("Left_lOg"),                      // 33
    Some("Left_aOg"),                      // 34
    Some("Left_mOg"),                      // 35
    Some("Left_pOg"),                      // 36
    Some("Left_Stellate"),                 // 37
    Some("Left_Porg"),                     // 38
    Some("Left_Aorg"),                     // 39
    Some("Right_Cerebral_Exterior"),       // 40 observed
    Some("Right_Cerebral_White_Matter"),   // 41 observed
    Some("Right_Cerebral_Cortex"),         // 42 observed
    Some("Right_Lateral_Ventricle"),       // 43 observed
    Some("Right_Inf_Lat_Vent"),            // 44 observed
    Some("Right_Cerebellum_Exterior"),     // 45
    Some("Right_Cerebellum_White_Matter"), // 46 observed
    Some("Right_Cerebellum_Cortex"),       // 47 observed
    None,                                  // 48 observed (empty)
    Some("Right_Thalamus"),                // 49 observed
    Some("Right_Caudate"),                 // 50 observed
    Some("Right_Putamen"),                 // 51 observed
    Some("Right_Pallidum"),                // 52 observed
    Some("Right_Hippocampus"),             // 53 observed
    Some("Right_Amygdala"),                // 54 observed
    Some("Right_Insula"),                  // 55
    Some("Right_Operculum"),               // 56
    Some("Right_Lesion"),                  // 57
    Some("Right_Accumbens_area"),          // 58 observed
    Some("Right_Substancia_Nigra"),        // 59
    Some("Right_VentralDC"),               // 60 observed
    Some("Right_undetermined"),            // 61
    Some("Right_vessel"),                  // 62 observed
    Some("Right_choroid_plexus"),          // 63 observed
    Some("Right_F3orb"),                   // 64
    Some("Right_lOg"),                     // 65
    Some("Right_aOg"),                     // 66
    Some("Right_mOg"),                     // 67
    Some("Right_pOg"),                     // 68
    Some("Right_Stellate"),                // 69
    Some("Right_Porg"),                    // 70
    Some("Right_Aorg"),                    // 71
    Some("Fifth_Ventricle"),               // 72 observed
    Some("Left_Interior"),                 // 73
    Some("Right_Interior"),                // 74
    None,                                  // 75 observed (empty)
    None,                                  // 76 observed (empty)
    Some("WM_hypointensities"),            // 77 observed
    Some("Left_WM_hypointensities"),       // 78 observed
    Some("Right_WM_hypointensities"),      // 79 observed
    Some("non_WM_hypointensities"),        // 80 observed
    Some("Left_non_WM_hypointensities"),   // 81 observed
    Some("Right_non_WM_hypointensities"),  // 82 observed
    Some("Left_F1"),                       // 83
    Some("Right_F1"),                      // 84
    Some("Optic_Chiasm"),                  // 85 observed
    Some("Corpus_Callosum"),               // 86
    Some("Left_Amygdala_Anterior"),        // 87
];

/// The name of `label` (empty when the list does not name it).
pub fn label_name(label: i32) -> &'static str {
    usize::try_from(label)
        .ok()
        .and_then(|l| NAMES.get(l).copied().flatten())
        .unwrap_or("")
}
