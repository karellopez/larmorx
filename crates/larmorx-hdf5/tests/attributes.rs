// SPDX-License-Identifier: Apache-2.0
//! Attributes, scalars, fill values, chunks of any shape and the reading of a dataset block by block.

use larmorx_hdf5::write::{AttributeValue, Dataset, Element, Writer};
use larmorx_hdf5::{Datatype, File};

const I16: Element = Element::Int {
    size: 2,
    signed: true,
};

fn voxels(n: usize) -> Vec<u8> {
    (0..n)
        .flat_map(|k| ((k * 37 % 1000) as i16 - 300).to_le_bytes())
        .collect()
}

#[test]
fn attributes_come_back() {
    let mut w = Writer::new(0);
    let root = w.root();
    let g = w.create_group(root, "g").unwrap();
    // More than a header's first chunk holds.
    for k in 0..40 {
        w.attribute(
            g,
            &format!("text{k}"),
            AttributeValue::Text(b"some words here"),
        )
        .unwrap();
    }
    let nothing = Dataset {
        element: Element::F64,
        dims: &[],
        chunks: None,
        fill: None,
        data: None,
    };
    let d = w.dataset(g, "scalar", &nothing).unwrap();
    w.attribute(d, "one", AttributeValue::F64(&[2.5])).unwrap();
    w.attribute(d, "many", AttributeValue::F64(&[1.0, -2.0, 3.0]))
        .unwrap();
    w.attribute(d, "single", AttributeValue::F32(&[0.5, 0.25]))
        .unwrap();
    w.attribute(d, "whole", AttributeValue::I32(&[-7])).unwrap();
    let long = vec![b'x'; 70_000];
    assert!(w.attribute(d, "long", AttributeValue::Text(&long)).is_err());
    let filled = w
        .dataset(
            g,
            "filled",
            &Dataset {
                fill: Some(&1.5f64.to_le_bytes()),
                data: Some(&9.0f64.to_le_bytes()),
                ..nothing
            },
        )
        .unwrap();
    w.attribute(filled, "words", AttributeValue::Text(b"ends here\0"))
        .unwrap();
    let f = File::from_bytes(w.finish()).unwrap();

    let of = |path: &str| f.attributes(f.resolve(path).unwrap()).unwrap();
    let group = of("/g");
    assert_eq!(group.len(), 40);
    assert!(
        group
            .iter()
            .all(|a| a.text(100) == Some(b"some words here"))
    );
    assert_eq!(group[3].text(4), Some(&b"some"[..]));
    let own = of("/g/scalar");
    let named = |n: &str| own.iter().find(|a| a.name == n.as_bytes()).unwrap();
    assert_eq!(named("one").doubles().unwrap(), [2.5]);
    assert_eq!((named("one").len(), named("one").space.rank()), (1, 0));
    assert_eq!(named("many").doubles().unwrap(), [1.0, -2.0, 3.0]);
    assert_eq!(named("many").ints().unwrap(), [1, -2, 3]);
    assert_eq!(named("single").doubles().unwrap(), [0.5, 0.25]);
    assert_eq!(named("whole").ints().unwrap(), [-7]);
    assert!(named("whole").text(9).is_none());
    assert_eq!(of("/g/filled")[0].text(100), Some(&b"ends here"[..]));

    let info = f.dataset(f.resolve("/g/filled").unwrap()).unwrap();
    assert_eq!(info.fill.value.as_deref(), Some(&1.5f64.to_le_bytes()[..]));
    assert_eq!(f.read_raw(&info, 1).unwrap(), 9.0f64.to_le_bytes());
    let info = f.dataset(f.resolve("/g/scalar").unwrap()).unwrap();
    assert_eq!((info.space.npoints(), info.space.rank()), (1, 0));
    assert!(matches!(info.dtype, Datatype::Float(_)));
    assert_eq!(f.read_raw(&info, 1).unwrap(), [0; 8]);
}

#[test]
fn chunks_of_any_shape_come_back() {
    let dims = [7u64, 6, 5];
    let data = voxels(210);
    for chunk in [[7u64, 6, 5], [1, 6, 5], [2, 4, 3], [3, 1, 5], [9, 9, 9]] {
        let mut w = Writer::new(0);
        let root = w.root();
        w.dataset(
            root,
            "v",
            &Dataset {
                element: I16,
                dims: &dims,
                chunks: Some((&chunk, 4)),
                fill: Some(&[0, 0]),
                data: Some(&data),
            },
        )
        .unwrap();
        let f = File::from_bytes(w.finish()).unwrap();
        let info = f.dataset(f.resolve("/v").unwrap()).unwrap();
        for threads in [1, 3] {
            assert_eq!(f.read_raw(&info, threads).unwrap(), data, "{chunk:?}");
            let mut out = vec![0; data.len()];
            f.read_blocks(&info, threads, |b| {
                b.rows(&dims, |from, to, n| {
                    out[2 * to..2 * (to + n)].copy_from_slice(&b.data[2 * from..2 * (from + n)]);
                });
            })
            .unwrap();
            assert_eq!(out, data, "{chunk:?}");
        }
    }
}
