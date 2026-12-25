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

/// The inverse, by elimination with the largest of each column as the pivot (Gauss and Jordan). A
/// singular matrix gives numbers that are none.
pub fn inverse(m: &Matrix) -> Matrix {
    let (mut a, mut b) = (*m, IDENTITY);
    for c in 0..4 {
        let mut p = c;
        for r in c + 1..4 {
            if a[r][c].abs() > a[p][c].abs() {
                p = r;
            }
        }
        a.swap(c, p);
        b.swap(c, p);
        let d = a[c][c];
        a[c].iter_mut().chain(&mut b[c]).for_each(|x| *x /= d);
        let (row, other) = (a[c], b[c]);
        for r in (0..4).filter(|&r| r != c) {
            let f = a[r][c];
            a[r].iter_mut().zip(row).for_each(|(x, y)| *x -= f * y);
            b[r].iter_mut().zip(other).for_each(|(x, y)| *x -= f * y);
        }
    }
    b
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
        assert!(!inverse(&of_rows([[0.0; 4]; 3]))[0][0].is_finite());
    }
}
