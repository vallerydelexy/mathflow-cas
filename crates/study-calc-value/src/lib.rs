//! The number model: what the calculator holds, and how it prints.
//!
//! A value is either **exact** (an integer or a fraction, kept as a reduced
//! rational) or **approximate** (an `f64`, printed to the device's precision).
//! Exactness is contagious in the device's direction: one approximate operand
//! makes the whole result approximate.
//!
//! ```
//! use study_calc_value::{format, Number, Settings};
//!
//! let sum = Number::exact(1, 3).add(&Number::exact(1, 6));
//! assert_eq!(format(&sum, &Settings::default()), "1/2");
//! ```

#![deny(missing_docs)]

use std::fmt;

pub mod complex;
pub mod expr;
pub mod matrix;
pub mod stats;
pub mod unit;

pub use complex::Complex;
pub use expr::{BinOp, Expr, Literal};
pub use matrix::Matrix;
pub use unit::{Quantity, Unit};

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

/// Significant digits `Float` prints with, measured on the device: twelve.
pub const SIGNIFICANT_DIGITS: usize = 12;

/// Below this magnitude the device switches to an exponent (`1.E-4`).
const SMALLEST_DECIMAL: f64 = 1e-3;

/// A calculator value.
#[derive(Clone, Debug, PartialEq)]
pub enum Number {
    /// Kept as written: integers and fractions do not round.
    Exact(BigRational),
    /// What a float says; printed to [`SIGNIFICANT_DIGITS`].
    Approx(f64),
    /// An exact answer the device keeps symbolic: `π`, `√2`, `√2/2`.
    Symbolic(Box<Expr>),
    /// `re + im·i`.
    Complex(Box<Complex>),
    /// A list: `{1, 2, 3}`.
    List(Vec<Number>),
    /// A value with a physical unit: `10_ft`.
    Quantity(Box<Quantity>),
    /// A matrix: `[1, 2; 3, 4]`.
    Matrix(Box<Matrix>),
}

/// Why an operation has no value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MathError {
    /// The divisor was zero.
    DivisionByZero,
    /// The operation is outside the real numbers, for now.
    Domain,
}

impl fmt::Display for MathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            MathError::DivisionByZero => "division by zero",
            MathError::Domain => "domain error",
        })
    }
}

impl std::error::Error for MathError {}

impl Number {
    /// An exact integer.
    #[must_use]
    pub fn integer(value: i64) -> Self {
        Number::Exact(BigRational::from_integer(BigInt::from(value)))
    }

    /// An exact fraction, reduced.
    #[must_use]
    pub fn exact(numerator: i64, denominator: i64) -> Self {
        Number::Exact(BigRational::new(
            BigInt::from(numerator),
            BigInt::from(denominator),
        ))
    }

    /// An exact value from a rational.
    #[must_use]
    pub fn rational(value: BigRational) -> Self {
        Number::Exact(value)
    }

    /// An approximate value.
    #[must_use]
    pub fn approx(value: f64) -> Self {
        Number::Approx(value)
    }

    /// Whether this value carries no rounding.
    #[must_use]
    pub fn is_exact(&self) -> bool {
        match self {
            Number::Exact(_) | Number::Symbolic(_) => true,
            Number::Complex(complex) => complex.re.is_exact() && complex.im.is_exact(),
            Number::List(items) => items.iter().all(Number::is_exact),
            Number::Quantity(quantity) => quantity.value.is_exact(),
            Number::Matrix(matrix) => matrix.is_exact(),
            Number::Approx(_) => false,
        }
    }

    /// An exact answer the device prints symbolically.
    #[must_use]
    pub fn symbolic(expression: Expr) -> Self {
        Number::Symbolic(Box::new(expression))
    }

    /// This value as an expression node, for building symbolic results.
    #[must_use]
    pub fn to_expr(&self) -> Expr {
        match self {
            Number::Exact(rational) => Expr::rational(rational),
            Number::Approx(number) => Expr::Literal(Literal::Decimal(format!("{number}"))),
            Number::Symbolic(expression) => (**expression).clone(),
            Number::Complex(complex) => Expr::Bin(
                BinOp::Add,
                Box::new(complex.re.to_expr()),
                Box::new(Expr::Bin(
                    BinOp::Mul,
                    Box::new(complex.im.to_expr()),
                    Box::new(Expr::Name("i".into())),
                )),
            ),
            Number::List(items) => Expr::List(items.iter().map(Number::to_expr).collect()),
            Number::Quantity(quantity) => Expr::Bin(
                BinOp::Mul,
                Box::new(quantity.value.to_expr()),
                Box::new(Expr::Name(format!("_{}", quantity.unit))),
            ),
            Number::Matrix(matrix) => Expr::Matrix(
                matrix
                    .rows
                    .iter()
                    .map(|row| row.iter().map(Number::to_expr).collect())
                    .collect(),
            ),
        }
    }

    /// The value as a float, losing exactness if it had any.
    #[must_use]
    pub fn to_f64(&self) -> f64 {
        match self {
            Number::Exact(rational) => rational.to_f64().unwrap_or(f64::NAN),
            Number::Approx(value) => *value,
            // A symbol has no float until something approximates it.
            Number::Symbolic(_) => f64::NAN,
            Number::Complex(complex) if complex.is_real() => complex.re.to_f64(),
            Number::Quantity(quantity) if quantity.unit.is_dimensionless() => {
                quantity.value.to_f64()
            }
            Number::Complex(_) | Number::List(_) | Number::Quantity(_) | Number::Matrix(_) => {
                f64::NAN
            }
        }
    }

    /// Whether the value is exactly zero.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        match self {
            Number::Exact(rational) => rational.is_zero(),
            Number::Approx(value) => *value == 0.0,
            Number::Symbolic(_) => false,
            Number::Complex(complex) => complex.re.is_zero() && complex.im.is_zero(),
            Number::List(items) => items.is_empty(),
            Number::Quantity(quantity) => quantity.value.is_zero(),
            Number::Matrix(_) => false,
        }
    }

    /// The quantity behind the value, when it carries a unit.
    #[must_use]
    pub fn as_quantity(&self) -> Option<Quantity> {
        match self {
            Number::Quantity(quantity) => Some((**quantity).clone()),
            _ => None,
        }
    }

    /// The symbol behind the value, when it is one.
    #[must_use]
    pub fn as_symbolic(&self) -> Option<&Expr> {
        match self {
            Number::Symbolic(expression) => Some(expression),
            _ => None,
        }
    }

    /// Whether this value is the exact number one.
    #[must_use]
    pub fn is_one(&self) -> bool {
        matches!(self, Number::Exact(rational) if rational.is_one())
    }

    /// Sum, exact while both sides are exact.
    #[must_use]
    pub fn add(&self, other: &Number) -> Number {
        if let (Number::Exact(a), Number::Exact(b)) = (self, other) {
            return Number::Exact(a + b);
        }
        match (self, other) {
            (Number::Complex(a), Number::Complex(b)) => {
                return Number::Complex(Box::new(a.add(b)));
            }
            (Number::Complex(a), b) => {
                return Number::Complex(Box::new(
                    a.add(&Complex::new(b.clone(), Number::integer(0))),
                ));
            }
            (a, Number::Complex(b)) => {
                return Number::Complex(Box::new(
                    Complex::new(a.clone(), Number::integer(0)).add(b),
                ));
            }
            (Number::List(a), Number::List(b)) if a.len() == b.len() => {
                return Number::List(a.iter().zip(b).map(|(x, y)| x.add(y)).collect());
            }
            _ => {}
        }
        match (self.as_quantity(), other.as_quantity()) {
            (Some(a), Some(b)) => {
                return match a.add(&b) {
                    Some(sum) => Number::Quantity(Box::new(sum)),
                    // Unlike dimensions: keep it visible rather than pretending.
                    None => Number::symbolic(Expr::Bin(
                        BinOp::Add,
                        Box::new(self.to_expr()),
                        Box::new(other.to_expr()),
                    )),
                };
            }
            (Some(a), None) => {
                let zero = Quantity::new(other.clone(), Unit::none());
                if let Some(sum) = a.add(&zero) {
                    return Number::Quantity(Box::new(sum));
                }
            }
            (None, Some(b)) => {
                let zero = Quantity::new(self.clone(), Unit::none());
                if let Some(sum) = zero.add(&b) {
                    return Number::Quantity(Box::new(sum));
                }
            }
            _ => {}
        }
        if matches!(self, Number::Symbolic(_)) || matches!(other, Number::Symbolic(_)) {
            if other.is_zero() {
                return self.clone();
            }
            if self.is_zero() {
                return other.clone();
            }
            return combine(BinOp::Add, self, other);
        }
        Number::Approx(self.to_f64() + other.to_f64())
    }

    /// Difference, exact while both sides are exact.
    #[must_use]
    pub fn sub(&self, other: &Number) -> Number {
        self.add(&other.neg())
    }

    /// Product, exact while both sides are exact.
    #[must_use]
    pub fn mul(&self, other: &Number) -> Number {
        if let (Number::Exact(a), Number::Exact(b)) = (self, other) {
            return Number::Exact(a * b);
        }
        match (self, other) {
            (Number::Complex(a), Number::Complex(b)) => {
                return Number::Complex(Box::new(a.mul(b)));
            }
            (Number::Complex(a), b) => {
                return Number::Complex(Box::new(
                    a.mul(&Complex::new(b.clone(), Number::integer(0))),
                ));
            }
            (a, Number::Complex(b)) => {
                return Number::Complex(Box::new(
                    Complex::new(a.clone(), Number::integer(0)).mul(b),
                ));
            }
            (Number::List(a), Number::List(b)) if a.len() == b.len() => {
                return Number::List(a.iter().zip(b).map(|(x, y)| x.mul(y)).collect());
            }
            _ => {}
        }
        if let (Some(a), Some(b)) = (self.as_quantity(), other.as_quantity()) {
            return Number::Quantity(Box::new(a.mul(&b)));
        }
        if let Some(a) = self.as_quantity() {
            return Number::Quantity(Box::new(a.mul(&Quantity::new(other.clone(), Unit::none()))));
        }
        if let Some(b) = other.as_quantity() {
            return Number::Quantity(Box::new(Quantity::new(self.clone(), Unit::none()).mul(&b)));
        }
        if self.is_zero() || other.is_zero() {
            return Number::integer(0);
        }
        if self.is_one() {
            return other.clone();
        }
        if other.is_one() {
            return self.clone();
        }
        if matches!(self, Number::Symbolic(_)) || matches!(other, Number::Symbolic(_)) {
            return combine(BinOp::Mul, self, other);
        }
        Number::Approx(self.to_f64() * other.to_f64())
    }

    /// Quotient; fails on a zero divisor.
    pub fn div(&self, other: &Number) -> Result<Number, MathError> {
        if other.is_zero() {
            return Err(MathError::DivisionByZero);
        }
        match (self, other) {
            (Number::Complex(a), Number::Complex(b)) => {
                return Ok(Number::Complex(Box::new(a.div(b)?)));
            }
            (Number::Complex(a), b) => {
                return Ok(Number::Complex(Box::new(
                    a.div(&Complex::new(b.clone(), Number::integer(0)))?,
                )));
            }
            (a, Number::Complex(b)) => {
                return Ok(Number::Complex(Box::new(
                    Complex::new(a.clone(), Number::integer(0)).div(b)?,
                )));
            }
            (Number::List(a), Number::List(b)) if a.len() == b.len() => {
                let mut out = Vec::with_capacity(a.len());
                for (x, y) in a.iter().zip(b) {
                    out.push(x.div(y)?);
                }
                return Ok(Number::List(out));
            }
            _ => {}
        }
        if let Some(a) = self.as_quantity() {
            let divisor = match other.as_quantity() {
                Some(b) => b,
                None => Quantity::new(other.clone(), Unit::none()),
            };
            return Ok(Number::Quantity(Box::new(a.div(&divisor)?)));
        }
        if let (Number::Exact(a), Number::Exact(b)) = (self, other) {
            return Ok(Number::Exact(a / b));
        }
        if matches!(self, Number::Symbolic(_)) || matches!(other, Number::Symbolic(_)) {
            if self.is_zero() {
                return Ok(Number::integer(0));
            }
            if other.is_one() {
                return Ok(self.clone());
            }
            return Ok(combine(BinOp::Div, self, other));
        }
        Ok(Number::Approx(self.to_f64() / other.to_f64()))
    }

    /// Negation.
    #[must_use]
    pub fn neg(&self) -> Number {
        match self {
            Number::Exact(rational) => Number::Exact(-rational.clone()),
            Number::Approx(value) => Number::Approx(-value),
            Number::Symbolic(expression) => Number::symbolic(Expr::Neg(expression.clone())),
            Number::Complex(complex) => Number::Complex(Box::new(complex.neg())),
            Number::List(items) => Number::List(items.iter().map(Number::neg).collect()),
            Number::Quantity(quantity) => Number::Quantity(Box::new(quantity.neg())),
            Number::Matrix(matrix) => Number::Matrix(Box::new(Matrix {
                rows: matrix
                    .rows
                    .iter()
                    .map(|row| row.iter().map(Number::neg).collect())
                    .collect(),
            })),
        }
    }

    /// Absolute value.
    #[must_use]
    pub fn abs(&self) -> Number {
        match self {
            Number::Exact(rational) => Number::Exact(rational.abs()),
            Number::Approx(value) => Number::Approx(value.abs()),
            Number::Symbolic(expression) => {
                Number::symbolic(Expr::Call("abs".into(), vec![(**expression).clone()]))
            }
            Number::Complex(complex) => Number::symbolic(Expr::Call(
                "abs".into(),
                vec![Number::Complex(complex.clone()).to_expr()],
            )),
            Number::List(items) => Number::List(items.iter().map(Number::abs).collect()),
            Number::Quantity(quantity) => {
                Number::Quantity(Box::new(Quantity::new(quantity.value.abs(), quantity.unit)))
            }
            Number::Matrix(_) => Number::symbolic(Expr::Call("abs".into(), vec![self.to_expr()])),
        }
    }

    /// `self` raised to an integer power, staying exact when it can.
    pub fn pow_integer(&self, exponent: i32) -> Result<Number, MathError> {
        if self.is_zero() && exponent < 0 {
            return Err(MathError::DivisionByZero);
        }
        if exponent == 0 {
            // `π^0` is exactly one; an approximate base keeps the dot the device
            // prints, so it stays approximate.
            return Ok(match self {
                Number::Approx(_) => Number::approx(1.0),
                Number::Exact(_)
                | Number::Symbolic(_)
                | Number::Complex(_)
                | Number::List(_)
                | Number::Quantity(_)
                | Number::Matrix(_) => Number::integer(1),
            });
        }
        match self {
            // Exactness is the base's: an approximate base stays approximate even
            // for `^ 0`, or the dot the device prints would disappear.
            Number::Exact(rational) => Ok(Number::Exact(rational.pow(exponent))),
            Number::Approx(value) => Ok(Number::Approx(value.powi(exponent))),
            Number::Symbolic(_) => Ok(combine(
                BinOp::Pow,
                self,
                &Number::integer(i64::from(exponent)),
            )),
            Number::Complex(complex) => {
                // Repeated multiplication keeps exactness, as the device does.
                let mut result = Number::integer(1);
                for _ in 0..exponent.abs() {
                    result = result.mul(&Number::Complex(complex.clone()));
                }
                if exponent < 0 {
                    Number::integer(1).div(&result)
                } else {
                    Ok(result)
                }
            }
            Number::List(_) | Number::Matrix(_) => Err(MathError::Domain),
            // `(10_m)^2` keeps its unit; only whole exponents make sense here.
            Number::Quantity(quantity) => Ok(Number::Quantity(Box::new(Quantity::new(
                quantity.value.pow_integer(exponent)?,
                quantity.unit,
            )))),
        }
    }

    /// The value as a rational, when it is exact and integral.
    #[must_use]
    pub fn as_integer(&self) -> Option<BigInt> {
        match self {
            Number::Exact(rational) if rational.is_integer() => Some(rational.numer().clone()),
            _ => None,
        }
    }

    /// The exact ratio behind the value, when there is one.
    #[must_use]
    pub fn as_rational(&self) -> Option<&BigRational> {
        match self {
            Number::Exact(rational) => Some(rational),
            Number::Complex(complex) => match complex.as_real() {
                Some(Number::Exact(rational)) => Some(rational),
                _ => None,
            },
            Number::Approx(_) | Number::Symbolic(_) | Number::List(_) => None,
            Number::Quantity(quantity) if quantity.unit.is_dimensionless() => {
                quantity.value.as_rational()
            }
            Number::Quantity(_) | Number::Matrix(_) => None,
        }
    }
}

/// `left op right` as one symbolic node; the caller has already applied the
/// simplifications it knows.
fn combine(op: BinOp, left: &Number, right: &Number) -> Number {
    Number::symbolic(Expr::Bin(
        op,
        Box::new(left.to_expr()),
        Box::new(right.to_expr()),
    ))
}

/// The unit an angle argument is given in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AngleUnit {
    /// Radians: the device's default.
    #[default]
    Radian,
    /// Degrees.
    Degree,
    /// Gradians, 400 to the turn.
    Gradian,
}

/// The document's Calculation Mode, which decides what a decimal literal means.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum NumberMode {
    /// The device's default: a decimal literal is approximate, everything else
    /// stays exact while it can.
    #[default]
    Auto,
    /// A decimal literal is read exactly (`1.5` is `3/2`).
    Exact,
    /// Everything through a float, including integer arithmetic (`2*3` is `6.`).
    Approximate,
}

impl NumberMode {
    /// Whether a decimal literal is read as an exact value.
    #[must_use]
    pub fn reads_decimals_exactly(self) -> bool {
        matches!(self, NumberMode::Exact)
    }
}

/// How many digits a result shows (`FloatAuto`, `Fix n`, `Sci n`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FloatMode {
    /// Up to [`SIGNIFICANT_DIGITS`], trimming trailing zeros.
    #[default]
    Auto,
    /// `FloatN`: `N` significant digits, as the trial document ships (`Float6`).
    Float(u8),
    /// Exactly `n` digits after the point.
    Fix(u8),
    /// `n` digits after the point, then an exponent.
    Sci(u8),
}

/// How the document prints complex answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ComplexFormat {
    /// Real only: `sqrt(-1)` is `"Error: Non-real result"`, as measured.
    #[default]
    Real,
    /// `3+4i`.
    Rectangular,
    /// `5·e^(0.927i)`.
    Polar,
}

/// The document's Base setting: how integers print.
///
/// Measured with Base = Hex on the device: `255` → `0hFF`, `10+6` → `0h10`
/// (entry literals are decimal), `0b1010` → `0hA`, and `1/3` is untouched.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Base {
    /// Digits as typed.
    #[default]
    Decimal,
    /// `0b1010`.
    Binary,
    /// `0o17`.
    Octal,
    /// `0hFF`, upper case.
    Hex,
}

/// The document settings that decide how a value prints.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Settings {
    /// Angle unit for trigonometric arguments.
    pub angle: AngleUnit,
    /// How complex answers print, and whether they are allowed at all.
    pub complex: ComplexFormat,
    /// Whether exact input stays exact.
    pub mode: NumberMode,
    /// Digit format.
    pub float: FloatMode,
    /// How integers print.
    pub base: Base,
}

impl Settings {
    /// The device's defaults: radians, exact, `FloatAuto`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Settings with degrees, keeping everything else at its default.
    #[must_use]
    pub fn degrees() -> Self {
        Self {
            angle: AngleUnit::Degree,
            ..Self::default()
        }
    }

    /// Settings that force approximate results.
    #[must_use]
    pub fn approximate() -> Self {
        Self {
            mode: NumberMode::Approximate,
            ..Self::default()
        }
    }
}

/// Renders `value` as the device's screen would.
#[must_use]
pub fn format(value: &Number, settings: &Settings) -> String {
    match value {
        Number::Exact(rational) if settings.base != Base::Decimal && rational.is_integer() => {
            format_integer_in_base(rational.numer(), settings.base)
        }
        Number::Exact(rational) => format_exact(rational),
        Number::Approx(number) if !number.is_finite() => "undef".to_string(),
        Number::Symbolic(expression) => expression.to_string(),
        Number::List(items) => {
            let parts: Vec<String> = items.iter().map(|item| format(item, settings)).collect();
            format!("{{{}}}", parts.join(", "))
        }
        Number::Complex(complex) => format_complex(complex, settings),
        Number::Matrix(matrix) => {
            let rows: Vec<String> = matrix
                .rows
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|cell| format(cell, settings))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .collect();
            format!("[{}]", rows.join("; "))
        }
        Number::Quantity(quantity) => {
            let value = format(&quantity.value, settings);
            if quantity.unit.is_dimensionless() {
                value
            } else {
                format!("{value}_{}", quantity.unit)
            }
        }
        Number::Approx(number) => match settings.float {
            FloatMode::Auto => format_auto(*number, SIGNIFICANT_DIGITS),
            FloatMode::Float(digits) => format_auto(*number, usize::from(digits)),
            FloatMode::Fix(digits) => format!("{number:.*}", usize::from(digits)),
            FloatMode::Sci(digits) => format_sci(*number, usize::from(digits), false),
        },
    }
}

/// `3+4i`, `i`, `-i`, `2.5+0.5i`; in Real format a complex value is refused by
/// whoever produced it, so this only runs where complex answers are allowed.
fn format_complex(complex: &Complex, settings: &Settings) -> String {
    if settings.complex == ComplexFormat::Polar && !complex.im.is_zero() {
        // `r·e^(θi)`, in the document's angle unit.
        let modulus = complex.modulus().map_or(f64::NAN, |value| value.to_f64());
        let mut angle = complex.argument();
        angle = match settings.angle {
            AngleUnit::Radian => angle,
            AngleUnit::Degree => angle.to_degrees(),
            AngleUnit::Gradian => angle.to_degrees() / 0.9,
        };
        let modulus = format(&Number::approx(modulus), settings);
        let angle = format(&Number::approx(angle), settings);
        return format!("{modulus}·e^({angle}i)");
    }
    let re = format(&complex.re, settings);
    let im = format(&complex.im, settings);
    if complex.im.is_zero() {
        return re;
    }
    let imaginary = match im.as_str() {
        "1" | "1." => "i".to_string(),
        "-1" | "-1." => "-i".to_string(),
        other => format!("{other}i"),
    };
    if complex.re.is_zero() {
        return imaginary;
    }
    if imaginary.starts_with('-') {
        return format!("{re} - {}", imaginary.trim_start_matches('-'));
    }
    format!("{re} + {imaginary}")
}

/// The square root of a value, exact or symbolic where it can be.
pub(crate) fn sqrt_number(value: &Number) -> Result<Number, MathError> {
    match value {
        Number::Exact(rational) if rational.is_negative() => Ok(Number::symbolic(
            Expr::square_root(Number::rational(-rational.clone()).to_expr()),
        )),
        Number::Exact(rational) => {
            let numerator = rational.numer().sqrt();
            let denominator = rational.denom().sqrt();
            if &(&numerator * &numerator) == rational.numer()
                && &(&denominator * &denominator) == rational.denom()
            {
                return Ok(Number::rational(BigRational::new(numerator, denominator)));
            }
            Ok(Number::symbolic(Expr::square_root(value.to_expr())))
        }
        other => Ok(Number::approx(other.to_f64().sqrt())),
    }
}

/// An integer in the document's base, with the device's prefix: `0hFF`,
/// `0b1010`, `0o17`.
fn format_integer_in_base(value: &BigInt, base: Base) -> String {
    let (sign, magnitude) = if value.sign() == num_bigint::Sign::Minus {
        ("-", -value.clone())
    } else {
        ("", value.clone())
    };
    let (prefix, digits) = match base {
        Base::Decimal => return format!("{value}"),
        Base::Binary => ("0b", magnitude.to_str_radix(2)),
        Base::Octal => ("0o", magnitude.to_str_radix(8)),
        Base::Hex => ("0h", magnitude.to_str_radix(16).to_uppercase()),
    };
    format!("{sign}{prefix}{digits}")
}

fn format_exact(rational: &BigRational) -> String {
    if rational.is_integer() {
        return rational.numer().to_string();
    }
    format!("{}/{}", rational.numer(), rational.denom())
}

fn format_auto(number: f64, digits: usize) -> String {
    if number == 0.0 {
        return "0.".to_string();
    }
    let magnitude = number.abs();
    // Compare magnitudes, not `log10`, which rounds `1e14 - 4 ulp` down to an
    // exponent of 13 and prints fifteen digits.
    // Measured thresholds: `150000000000.` stays decimal, `1.5E12` does not;
    // `0.001` stays decimal, `1.E-4` does not.
    if magnitude >= 10f64.powi(digits as i32) || magnitude < SMALLEST_DECIMAL {
        return format_sci(number, digits.saturating_sub(1), true);
    }
    let exponent = magnitude.log10().floor() as i32;
    let decimals = (digits as i32 - 1 - exponent).max(0) as usize;
    let mut text = format!("{number:.*}", decimals);
    if text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
    } else {
        // An approximate whole number keeps a trailing dot, as the device shows it.
        text.push('.');
    }
    text
}

fn format_sci(number: f64, digits: usize, trim: bool) -> String {
    let raw = format!("{number:.*e}", digits);
    let (mantissa, exponent) = match raw.split_once('e') {
        Some((mantissa, exponent)) => (mantissa.to_string(), exponent.parse::<i32>().unwrap_or(0)),
        None => (raw, 0),
    };
    let mantissa = if trim {
        let mut trimmed = mantissa;
        while trimmed.contains('.') && trimmed.ends_with('0') {
            trimmed.pop();
        }
        trimmed
    } else {
        mantissa
    };
    format!("{mantissa}E{exponent}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exact(numerator: i64, denominator: i64, settings: &Settings) -> String {
        format(&Number::exact(numerator, denominator), settings)
    }

    #[test]
    fn exact_fractions_stay_fractions() {
        let settings = Settings::default();
        assert_eq!(exact(4, 2, &settings), "2");
        assert_eq!(exact(1, 2, &settings), "1/2");
        assert_eq!(exact(-3, 5, &settings), "-3/5");
        assert_eq!(exact(7, 6, &settings), "7/6");
    }

    #[test]
    fn exactness_is_contagious() {
        let settings = Settings::default();
        let mixed = Number::exact(1, 2).add(&Number::approx(0.25));
        assert_eq!(format(&mixed, &settings), "0.75");
        assert!(Number::exact(1, 2).add(&Number::exact(1, 2)).is_exact());
    }

    #[test]
    fn approximate_whole_numbers_keep_their_dot() {
        let settings = Settings::default();
        assert_eq!(format(&Number::approx(2.0), &settings), "2.");
        assert_eq!(format(&Number::approx(-0.5), &settings), "-0.5");
        assert_eq!(format(&Number::approx(0.0), &settings), "0.");
    }

    #[test]
    fn auto_prints_fourteen_significant_digits() {
        let settings = Settings::default();
        // Twelve significant digits, as the device's Float shows them.
        assert_eq!(
            format(&Number::approx(1.0 / 3.0), &settings),
            "0.333333333333"
        );
        assert_eq!(
            format(&Number::approx(std::f64::consts::PI), &settings),
            "3.14159265359"
        );
    }

    #[test]
    fn big_and_small_values_use_an_exponent() {
        let settings = Settings::default();
        assert_eq!(format(&Number::approx(1.5e20), &settings), "1.5E20");
        assert_eq!(format(&Number::approx(2.5e-7), &settings), "2.5E-7");
        // Measured: the threshold is 1e-3 and a whole mantissa keeps its dot.
        assert_eq!(format(&Number::approx(0.001), &settings), "0.001");
        assert_eq!(format(&Number::approx(0.0001), &settings), "1.E-4");
        assert_eq!(
            format(&Number::approx(150_000_000_000.0), &settings),
            "150000000000."
        );
        assert_eq!(format(&Number::approx(1.5e12), &settings), "1.5E12");
    }

    #[test]
    fn fix_and_sci_keep_their_digits() {
        let fix = Settings {
            float: FloatMode::Fix(2),
            ..Settings::default()
        };
        assert_eq!(format(&Number::approx(std::f64::consts::PI), &fix), "3.14");
        assert_eq!(format(&Number::approx(2.0), &fix), "2.00");

        let sci = Settings {
            float: FloatMode::Sci(3),
            ..Settings::default()
        };
        assert_eq!(
            format(&Number::approx(std::f64::consts::PI), &sci),
            "3.142E0"
        );
    }

    #[test]
    fn complex_answers_keep_their_parts() {
        let settings = Settings {
            complex: ComplexFormat::Rectangular,
            ..Settings::default()
        };
        let i = Number::Complex(Box::new(Complex::i()));
        // i^2 is -1 exactly.
        assert_eq!(format(&i.pow_integer(2).unwrap(), &settings), "-1");
        // (3+4i) + (1-4i) = 4
        let sum = Number::Complex(Box::new(Complex::new(
            Number::integer(3),
            Number::integer(4),
        )))
        .add(&Number::Complex(Box::new(Complex::new(
            Number::integer(1),
            Number::integer(-4),
        ))));
        assert_eq!(format(&sum, &settings), "4");
        // (1+i)(1-i) = 2
        let product = Number::Complex(Box::new(Complex::new(
            Number::integer(1),
            Number::integer(1),
        )))
        .mul(&Number::Complex(Box::new(Complex::new(
            Number::integer(1),
            Number::integer(-1),
        ))));
        assert_eq!(format(&product, &settings), "2");
        // Printing: 3+4i, i, -i, and a negative imaginary part.
        assert_eq!(
            format(
                &Number::Complex(Box::new(Complex::new(
                    Number::integer(3),
                    Number::integer(4)
                ))),
                &settings
            ),
            "3 + 4i"
        );
        assert_eq!(
            format(
                &Number::Complex(Box::new(Complex::new(
                    Number::integer(3),
                    Number::integer(-4)
                ))),
                &settings
            ),
            "3 - 4i"
        );
        assert_eq!(format(&i, &settings), "i");
        assert_eq!(format(&i.neg(), &settings), "-i");
    }

    #[test]
    fn polar_complex_prints_a_modulus_and_an_angle() {
        let polar = Settings {
            complex: ComplexFormat::Polar,
            ..Settings::default()
        };
        let value = Number::Complex(Box::new(Complex::new(
            Number::integer(3),
            Number::integer(4),
        )));
        // 3+4i is 5 at 0.9273 radians.
        assert_eq!(format(&value, &polar), "5.·e^(0.927295218002i)");
        let degrees = Settings {
            angle: AngleUnit::Degree,
            ..polar
        };
        assert_eq!(format(&value, &degrees), "5.·e^(53.1301023542i)");
        // A real number has no angle.
        assert_eq!(format(&Number::integer(4), &polar), "4");
    }

    #[test]
    fn a_list_prints_as_the_device_writes_it() {
        let settings = Settings::default();
        let list = Number::List(vec![Number::integer(1), Number::exact(1, 2)]);
        assert_eq!(format(&list, &settings), "{1, 1/2}");
    }

    #[test]
    fn arithmetic_keeps_fractions_reduced() {
        let settings = Settings::default();
        let sum = Number::exact(1, 3).add(&Number::exact(1, 6));
        assert_eq!(format(&sum, &settings), "1/2");
        let product = Number::exact(3, 4).mul(&Number::exact(8, 9));
        assert_eq!(format(&product, &settings), "2/3");
        let quotient = Number::exact(1, 2)
            .div(&Number::exact(1, 3))
            .expect("no zero divisor");
        assert_eq!(format(&quotient, &settings), "3/2");
    }

    #[test]
    fn division_by_zero_is_an_error() {
        assert_eq!(
            Number::exact(1, 2).div(&Number::integer(0)),
            Err(MathError::DivisionByZero)
        );
    }

    #[test]
    fn powers_stay_exact() {
        let settings = Settings::default();
        assert_eq!(
            format(&Number::integer(2).pow_integer(10).unwrap(), &settings),
            "1024"
        );
        assert_eq!(
            format(&Number::integer(2).pow_integer(-3).unwrap(), &settings),
            "1/8"
        );
    }
}
