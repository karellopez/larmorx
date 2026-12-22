// SPDX-License-Identifier: Apache-2.0
//! The names of FreeSurfer's structure labels as its programs print them (`Left_Hippocampus` for
//! 17): `label_names.txt`, collected from the official `mri_info`'s report of a volume whose
//! frames hold every label from -200 to 20,000.

/// The name of a label; empty for one FreeSurfer has no name for.
pub fn label_name(label: i32) -> &'static str {
    include_str!("label_names.txt")
        .lines()
        .filter_map(|line| line.split_once(' '))
        .find_map(|(number, name)| (number.parse() == Ok(label)).then_some(name))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::label_name;

    #[test]
    fn labels_have_names() {
        assert_eq!(label_name(17), "Left_Hippocampus");
        assert_eq!(label_name(5322), "Right Cingulum Bundle - Dorsal");
        assert_eq!((label_name(9), label_name(-1)), ("", ""));
    }
}
