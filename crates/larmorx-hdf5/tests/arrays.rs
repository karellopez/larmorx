// SPDX-License-Identifier: Apache-2.0
//! Arrays of several dimensions and integer types, and a writer whose data go straight to its file.

use larmorx_hdf5::File;
use larmorx_hdf5::write::{Element, Writer};

const DIMS: [u64; 3] = [5, 4, 3];

fn fill(w: &mut Writer) {
    let root = w.root();
    let g = w.create_group(root, "g").expect("a group");
    for (size, signed) in [
        (1u8, false),
        (1, true),
        (2, false),
        (2, true),
        (4, false),
        (4, true),
        (8, false),
        (8, true),
    ] {
        for level in [None, Some(5)] {
            let name = format!("i{size}{signed}{level:?}");
            let bytes: Vec<u8> = (0..60u64 * u64::from(size))
                .map(|k| (k * 7 % 251) as u8)
                .collect();
            w.write_array(
                g,
                &name,
                Element::Int { size, signed },
                &DIMS,
                &bytes,
                level,
            )
            .expect("integers");
        }
    }
    let floats: Vec<u8> = (0..60)
        .flat_map(|k| (k as f32 / 7.0).to_le_bytes())
        .collect();
    w.write_array(g, "f", Element::F32, &DIMS, &floats, Some(1))
        .expect("floats");
}

#[test]
fn arrays_come_back_and_both_writers_agree() {
    let dir = tempfile::tempdir().expect("a folder");
    let mut held = Writer::new(0);
    fill(&mut held);
    let bytes = held.finish();
    let path = dir.path().join("a.h5");
    let file = std::fs::File::create(&path).expect("a file");
    let mut direct = Writer::into_file(0, file);
    fill(&mut direct);
    direct.finish_file().expect("written");
    assert!(
        std::fs::read(&path).expect("the file") == bytes,
        "the two writers differ"
    );

    let f = File::open(&path).expect("an HDF5 file");
    for name in ["i2trueNone", "i2trueSome(5)", "i8falseSome(5)"] {
        let info = f
            .dataset(f.resolve(&format!("/g/{name}")).expect("its place"))
            .expect("a dataset");
        assert_eq!(info.space.dims(), DIMS);
        let size = if name.starts_with("i2") { 2 } else { 8 };
        let want: Vec<u8> = (0..60u64 * size).map(|k| (k * 7 % 251) as u8).collect();
        assert_eq!(f.read_raw(&info, 1).expect("its values"), want, "{name}");
    }
    assert!(
        Writer::new(0)
            .write_array(
                Writer::new(0).root(),
                "x",
                Element::F64,
                &[2],
                &[0; 3],
                None
            )
            .is_err(),
        "bytes that are not the array's"
    );
}
