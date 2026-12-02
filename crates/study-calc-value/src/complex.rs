//! Complex numbers, kept exact when their parts are.

use num_rational::BigRational;

use crate::{MathError, Number};

/// `re + im·i`, with each part a value of its own so `3+4i` stays exact.
#[derive(Clone, Debug, PartialEq)]
pub struct Complex {
    /// The real part.
    pub re: Number,
    /// The imaginary part.
    pub im: Number,
}

impl Complex {
    /// A complex number from its parts.
    #[must_use]
    pub fn new(re: Number, im: Number) -> Self {
        Complex { re, im }
    }

    /// The imaginary unit.
    #[must_use]
    pub fn i() -> Self {
        Complex {
            re: Number::integer(0),
            im: Number::integer(1),
        }
    }

    /// Whether this is a real number in disguise.
    #[must_use]
    pub fn is_real(&self) -> bool {
        self.im.is_zero()
    }

    /// Sum.
    #[must_use]
    pub fn add(&self, other: &Complex) -> Complex {
        Complex::new(self.re.add(&other.re), self.im.add(&other.im))
    }

    /// Difference.
    #[must_use]
    pub fn sub(&self, other: &Complex) -> Complex {
        self.add(&other.neg())
    }

    /// Product: `(a+bi)(c+di) = (ac-bd) + (ad+bc)i`.
    #[must_use]
    pub fn mul(&self, other: &Complex) -> Complex {
        let real = self.re.mul(&other.re).sub(&self.im.mul(&other.im));
        let imaginary = self.re.mul(&other.im).add(&self.im.mul(&other.re));
        Complex::new(real, imaginary)
    }

    /// Quotient, by the conjugate of the divisor.
    pub fn div(&self, other: &Complex) -> Result<Complex, MathError> {
        let denominator = other.re.mul(&other.re).add(&other.im.mul(&other.im));
        if denominator.is_zero() {
            return Err(MathError::DivisionByZero);
        }
        let real = self.re.mul(&other.re).add(&self.im.mul(&other.im));
        let imaginary = self.im.mul(&other.re).sub(&self.re.mul(&other.im));
        Ok(Complex::new(
            real.div(&denominator)?,
            imaginary.div(&denominator)?,
        ))
    }

    /// Negation.
    #[must_use]
    pub fn neg(&self) -> Complex {
        Complex::new(self.re.neg(), self.im.neg())
    }

    /// The conjugate, `a - bi`.
    #[must_use]
    pub fn conjugate(&self) -> Complex {
        Complex::new(self.re.clone(), self.im.neg())
    }

    /// The modulus, `√(a²+b²)`, exact when it comes out even.
    pub fn modulus(&self) -> Result<Number, MathError> {
        let squared = self.re.mul(&self.re).add(&self.im.mul(&self.im));
        crate::sqrt_number(&squared)
    }

    /// The argument in radians, `atan2(im, re)`.
    #[must_use]
    pub fn argument(&self) -> f64 {
        self.im.to_f64().atan2(self.re.to_f64())
    }

    /// The exact value when the imaginary part is zero.
    #[must_use]
    pub fn as_real(&self) -> Option<&Number> {
        if self.is_real() {
            Some(&self.re)
        } else {
            None
        }
    }

    /// The part as a rational, when both parts are real and exact.
    #[must_use]
    pub fn as_rational(&self) -> Option<BigRational> {
        match self.as_real()? {
            Number::Exact(rational) => Some(rational.clone()),
            _ => None,
        }
    }
}
