// SPDX-License-Identifier: Apache-2.0
//! Matrices of four by four single-precision numbers, multiplied and inverted as the specifications say.

/// Four rows of four.
pub type Matrix = [[f32; 4]; 4];

pub const IDENTITY: Matrix = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// `a` times `b`: each element the sum, in double precision, of four single-precision products.
pub fn product(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|i| {
        std::array::from_fn(|j| (0..4).map(|k| f64::from(a[i][k] * b[k][j])).sum::<f64>() as f32)
    })
}

/// The inverse, by elimination with the largest of each column as the pivot: downwards first, each row
/// divided by its pivot, then upwards from the last one. In single precision this order gives Workbench's
/// numbers bit for bit (`validation/investigations/workbench-cleanroom/places.py`).
///
/// A singular matrix has none. Workbench reduces the matrix with the identity beside it as eight columns:
/// one without a pivot is passed over, and the next one's pivot takes the row (observed; numbers without a
/// meaning, but always the same).
pub fn inverse(m: &Matrix) -> Matrix {
    let mut a: [[f32; 8]; 4] = std::array::from_fn(|r| {
        std::array::from_fn(|c| if c < 4 { m[r][c] } else { IDENTITY[r][c - 4] })
    });
    let clear = |a: &mut [[f32; 8]; 4], r: usize, pivot: &[f32; 8], c: usize| {
        let f = a[r][c];
        a[r].iter_mut().zip(pivot).for_each(|(x, y)| *x -= f * y);
    };
    // the column of each row's pivot
    let mut pivots = [0; 4];
    let mut row = 0;
    for c in 0..8 {
        if row == 4 {
            break;
        }
        let mut p = row;
        for r in row + 1..4 {
            if a[r][c].abs() > a[p][c].abs() {
                p = r;
            }
        }
        if a[p][c] == 0.0 {
            continue;
        }
        a.swap(row, p);
        let d = a[row][c];
        a[row].iter_mut().for_each(|x| *x /= d);
        let pivot = a[row];
        (row + 1..4).for_each(|r| clear(&mut a, r, &pivot, c));
        pivots[row] = c;
        row += 1;
    }
    for low in (1..row).rev() {
        let pivot = a[low];
        (0..low).for_each(|r| clear(&mut a, r, &pivot, pivots[low]));
    }
    a.map(|r| [r[4], r[5], r[6], r[7]])
}

/// Three rows as a matrix whose fourth is 0 0 0 1.
pub fn of_rows(rows: [[f32; 4]; 3]) -> Matrix {
    [rows[0], rows[1], rows[2], IDENTITY[3]]
}

/// The determinant of the upper three by three, in double precision.
pub fn handedness(m: &Matrix) -> f64 {
    let c = |r: usize, k: usize| f64::from(m[r][k]);
    c(0, 0) * (c(1, 1) * c(2, 2) - c(1, 2) * c(2, 1))
        - c(0, 1) * (c(1, 0) * c(2, 2) - c(1, 2) * c(2, 0))
        + c(0, 2) * (c(1, 0) * c(2, 1) - c(1, 1) * c(2, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_inverse_turns_back() {
        let m = of_rows([
            [0.0, 2.0, 0.1, 5.0],
            [-3.0, 0.2, 0.0, 7.0],
            [0.3, 0.0, 1.5, -9.0],
        ]);
        let p = product(&inverse(&m), &m);
        for (r, want) in p.iter().zip(IDENTITY) {
            for (x, w) in r.iter().zip(want) {
                assert!((x - w).abs() < 1e-5, "{p:?}");
            }
        }
        assert!(handedness(&m) > 0.0);
        // (what the official program makes of one without a third axis)
        let flat = of_rows([[-2.0, 0.0, 0.0, 16.0], [0.0, 2.0, 0.0, 0.0], [0.0; 4]]);
        assert_eq!(
            inverse(&flat),
            [
                [-0.5, 0.0, 0.0, 8.0],
                [0.0, 0.5, 0.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [0.0, 0.0, 1.0, 0.0]
            ]
        );
    }
}
