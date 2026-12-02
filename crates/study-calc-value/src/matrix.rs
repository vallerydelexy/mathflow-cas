//! Matrices, as the device writes them: `[1, 2; 3, 4]`.
//!
//! Determinants stay exact when every entry is exact; elimination-based answers
//! (`inv`, `rref`) go through floats, which is what the device's approximate
//! display shows anyway.

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};

use crate::{MathError, Number};

/// A matrix: rows of values, all the same length.
#[derive(Clone, Debug, PartialEq)]
pub struct Matrix {
    /// The rows.
    pub rows: Vec<Vec<Number>>,
}

impl Matrix {
    /// A matrix from its rows; refuses an empty or ragged one.
    pub fn new(rows: Vec<Vec<Number>>) -> Result<Self, MathError> {
        let width = rows.first().map_or(0, Vec::len);
        if width == 0 || rows.iter().any(|row| row.len() != width) {
            return Err(MathError::Domain);
        }
        Ok(Matrix { rows })
    }

    /// The shape: rows, columns.
    #[must_use]
    pub fn shape(&self) -> (usize, usize) {
        (self.rows.len(), self.rows[0].len())
    }

    /// Whether every entry is exact.
    #[must_use]
    pub fn is_exact(&self) -> bool {
        self.rows.iter().flatten().all(Number::is_exact)
    }

    /// The transpose.
    #[must_use]
    pub fn transpose(&self) -> Matrix {
        let (height, width) = self.shape();
        Matrix {
            rows: (0..width)
                .map(|column| {
                    (0..height)
                        .map(|row| self.rows[row][column].clone())
                        .collect()
                })
                .collect(),
        }
    }

    /// The identity of order `size`.
    #[must_use]
    pub fn identity(size: usize) -> Matrix {
        Matrix {
            rows: (0..size)
                .map(|row| {
                    (0..size)
                        .map(|column| Number::integer(i64::from(row == column)))
                        .collect()
                })
                .collect(),
        }
    }

    /// The determinant: exact for an exact square matrix, by elimination.
    #[allow(clippy::needless_range_loop)]
    pub fn determinant(&self) -> Result<Number, MathError> {
        let (height, width) = self.shape();
        if height != width {
            return Err(MathError::Domain);
        }
        if self.is_exact() {
            let mut cells: Vec<Vec<BigRational>> = self
                .rows
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|cell| match cell {
                            Number::Exact(rational) => rational.clone(),
                            _ => BigRational::zero(),
                        })
                        .collect()
                })
                .collect();
            let mut sign = 1_i64;
            let mut determinant = BigRational::one();
            for column in 0..width {
                let Some(pivot) = (column..height).find(|row| !cells[*row][column].is_zero())
                else {
                    return Ok(Number::integer(0));
                };
                if pivot != column {
                    cells.swap(pivot, column);
                    sign = -sign;
                }
                let pivot_value = cells[column][column].clone();
                determinant *= &pivot_value;
                for row in (column + 1)..height {
                    let factor = cells[row][column].clone() / &pivot_value;
                    for inner in column..width {
                        let subtract = factor.clone() * cells[column][inner].clone();
                        cells[row][inner] -= subtract;
                    }
                }
            }
            return Ok(Number::rational(
                determinant * BigRational::from_integer(BigInt::from(sign)),
            ));
        }
        let mut cells = self.to_f64();
        Ok(Number::approx(determinant_f64(&mut cells)))
    }

    /// The inverse, by Gauss-Jordan elimination over floats.
    pub fn inverse(&self) -> Result<Matrix, MathError> {
        let (height, width) = self.shape();
        if height != width {
            return Err(MathError::Domain);
        }
        // A singular matrix has no inverse: say so rather than returning the
        // remains of a failed elimination.
        let mut probe = self.to_f64();
        if determinant_f64(&mut probe).abs() < 1e-12 {
            return Err(MathError::Domain);
        }
        let augmented = augment(&self.to_f64(), &identity_f64(height));
        let reduced = reduce(&augmented)?;
        let right: Vec<Vec<f64>> = reduced.iter().map(|row| row[width..].to_vec()).collect();
        if !right.iter().flatten().all(|value| value.is_finite()) {
            return Err(MathError::Domain);
        }
        Matrix::new(
            right
                .into_iter()
                .map(|row| row.into_iter().map(Number::approx).collect())
                .collect(),
        )
    }

    /// The reduced row echelon form, as the device's `rref` reports it.
    pub fn rref(&self) -> Result<Matrix, MathError> {
        let reduced = reduce(&self.to_f64())?;
        Matrix::new(
            reduced
                .into_iter()
                .map(|row| row.into_iter().map(Number::approx).collect())
                .collect(),
        )
    }

    /// The product with another matrix.
    pub fn multiply(&self, other: &Matrix) -> Matrix {
        let (height, width) = self.shape();
        let (other_height, other_width) = other.shape();
        assert_eq!(width, other_height, "inner dimensions must agree");
        Matrix {
            rows: (0..height)
                .map(|row| {
                    (0..other_width)
                        .map(|column| {
                            let mut sum = Number::integer(0);
                            for inner in 0..width {
                                sum =
                                    sum.add(&self.rows[row][inner].mul(&other.rows[inner][column]));
                            }
                            sum
                        })
                        .collect()
                })
                .collect(),
        }
    }

    /// The entries as floats.
    #[must_use]
    pub fn to_f64(&self) -> Vec<Vec<f64>> {
        self.rows
            .iter()
            .map(|row| row.iter().map(Number::to_f64).collect())
            .collect()
    }
}

fn identity_f64(size: usize) -> Vec<Vec<f64>> {
    (0..size)
        .map(|row| {
            (0..size)
                .map(|column| if row == column { 1.0 } else { 0.0 })
                .collect()
        })
        .collect()
}

fn augment(left: &[Vec<f64>], right: &[Vec<f64>]) -> Vec<Vec<f64>> {
    left.iter()
        .zip(right)
        .map(|(a, b)| a.iter().copied().chain(b.iter().copied()).collect())
        .collect()
}

#[allow(clippy::needless_range_loop)]
fn determinant_f64(cells: &mut [Vec<f64>]) -> f64 {
    let size = cells.len();
    let mut determinant = 1.0;
    for column in 0..size {
        let Some(pivot) = (column..size).find(|row| cells[*row][column].abs() > 1e-12) else {
            return 0.0;
        };
        if pivot != column {
            cells.swap(pivot, column);
            determinant = -determinant;
        }
        determinant *= cells[column][column];
        for row in (column + 1)..size {
            let factor = cells[row][column] / cells[column][column];
            for inner in column..size {
                cells[row][inner] -= factor * cells[column][inner];
            }
        }
    }
    determinant
}

/// Gauss-Jordan elimination to reduced row echelon form.
#[allow(clippy::needless_range_loop)]
fn reduce(cells: &[Vec<f64>]) -> Result<Vec<Vec<f64>>, MathError> {
    let height = cells.len();
    if height == 0 {
        return Err(MathError::Domain);
    }
    let width = cells[0].len();
    let mut cells = cells.to_vec();
    let mut row = 0;
    for column in 0..width {
        if row >= height {
            break;
        }
        let Some(pivot) = (row..height).find(|candidate| cells[*candidate][column].abs() > 1e-12)
        else {
            continue;
        };
        cells.swap(pivot, row);
        let pivot_value = cells[row][column];
        for inner in column..width {
            cells[row][inner] /= pivot_value;
        }
        for other in 0..height {
            if other == row {
                continue;
            }
            let factor = cells[other][column];
            if factor == 0.0 {
                continue;
            }
            for inner in column..width {
                cells[other][inner] -= factor * cells[row][inner];
            }
        }
        row += 1;
    }
    Ok(cells)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn integers(rows: &[&[i64]]) -> Matrix {
        Matrix::new(
            rows.iter()
                .map(|row| row.iter().map(|value| Number::integer(*value)).collect())
                .collect(),
        )
        .expect("a matrix")
    }

    #[test]
    fn a_ragged_matrix_is_refused() {
        assert!(Matrix::new(vec![
            vec![Number::integer(1)],
            vec![Number::integer(2), Number::integer(3)]
        ])
        .is_err());
        assert!(Matrix::new(Vec::new()).is_err());
    }

    #[test]
    fn the_determinant_is_exact_when_it_can_be() {
        let matrix = integers(&[&[1, 2], &[3, 4]]);
        assert_eq!(matrix.determinant(), Ok(Number::integer(-2)));
        let singular = integers(&[&[1, 2], &[2, 4]]);
        assert_eq!(singular.determinant(), Ok(Number::integer(0)));
        assert!(integers(&[&[1, 2, 3], &[4, 5, 6]]).determinant().is_err());
    }

    #[test]
    fn the_inverse_is_the_identity_times_it() {
        let matrix = integers(&[&[1, 2], &[3, 4]]);
        let inverse = matrix.inverse().expect("invertible");
        let product = matrix.multiply(&inverse);
        let expected = Matrix::identity(2).to_f64();
        for (row, want) in product.to_f64().iter().zip(expected) {
            for (cell, aim) in row.iter().zip(want) {
                assert!((cell - aim).abs() < 1e-9, "{cell} != {aim}");
            }
        }
        assert!(integers(&[&[1, 2], &[2, 4]]).inverse().is_err());
    }

    #[test]
    fn elimination_reaches_the_identity() {
        let reduced = integers(&[&[1, 2], &[3, 4]]).rref().expect("reduces");
        assert_eq!(reduced.to_f64(), vec![vec![1.0, 0.0], vec![0.0, 1.0]]);
    }

    #[test]
    fn a_transpose_swaps_the_shape() {
        let matrix = integers(&[&[1, 2, 3], &[4, 5, 6]]);
        assert_eq!(matrix.shape(), (2, 3));
        assert_eq!(matrix.transpose().shape(), (3, 2));
    }
}
