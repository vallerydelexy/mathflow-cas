//! The expression tree: what a typed line parses to, and what a symbolic answer
//! is. It lives here, in the leaf crate, so a value can hold one.
//!
//! It is shared by the parser (which builds it), the evaluator (which returns it
//! for exact answers the device keeps symbolic) and the display (which prints it
//! back unambiguously).

use std::fmt;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};

/// A binary operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    /// `+`
    Add,
    /// `-`
    Sub,
    /// `*`, written or implied.
    Mul,
    /// `/`
    Div,
    /// `^`, right-associative.
    Pow,
}

impl BinOp {
    /// The character the display prints for this operator.
    #[must_use]
    pub fn symbol(self) -> char {
        match self {
            BinOp::Add => '+',
            BinOp::Sub => '-',
            BinOp::Mul => '*',
            BinOp::Div => '/',
            BinOp::Pow => '^',
        }
    }

    /// Printing precedence: how tightly the operator binds.
    fn precedence(self) -> u8 {
        match self {
            BinOp::Add | BinOp::Sub => 1,
            BinOp::Mul | BinOp::Div => 2,
            BinOp::Pow => 3,
        }
    }
}

/// A number as it was typed. A decimal literal is not a fraction: the device
/// keeps `1.5` as a decimal in Auto mode and only reads it exactly in Exact mode.
#[derive(Clone, Debug, PartialEq)]
pub enum Literal {
    /// Digits with no point: exact in every mode.
    Integer(BigInt),
    /// A decimal literal, kept as typed (`1.5`, `1.5e-2`).
    Decimal(String),
}

impl Literal {
    /// An exact integer literal.
    #[must_use]
    pub fn integer(value: i64) -> Self {
        Literal::Integer(BigInt::from(value))
    }

    /// The value this literal has in Exact (`exact`) or Auto / Approximate mode.
    ///
    /// Measured on the device: `1.5` is `3/2` in Exact mode and a decimal `1.5`
    /// in Auto, where `1.5-3/2` then prints `0.`.
    #[must_use]
    pub fn as_number(&self, exact: bool) -> crate::Number {
        match self {
            Literal::Integer(digits) => {
                crate::Number::rational(BigRational::from_integer(digits.clone()))
            }
            Literal::Decimal(text) if exact => crate::Number::rational(decimal_to_rational(text)),
            Literal::Decimal(text) => {
                crate::Number::approx(text.parse::<f64>().unwrap_or(f64::NAN))
            }
        }
    }
}

/// `1.5` is `3/2`, `1.5e-2` is `3/200`: the decimal read exactly.
fn decimal_to_rational(text: &str) -> BigRational {
    let (mantissa, exponent) = match text.find(['e', 'E']) {
        Some(position) => (
            &text[..position],
            text[position + 1..].parse::<i32>().unwrap_or(0),
        ),
        None => (text, 0),
    };
    let (whole, fraction) = match mantissa.split_once('.') {
        Some((whole, fraction)) => (whole, fraction),
        None => (mantissa, ""),
    };
    let digits: String = format!("{whole}{fraction}");
    let numerator = digits.parse::<BigInt>().unwrap_or_else(|_| BigInt::from(0));
    let scale = fraction.len() as i32 - exponent;
    let ten = BigRational::from_integer(BigInt::from(10));
    let mut value = BigRational::from_integer(numerator);
    if scale > 0 {
        value /= ten.pow(scale);
    } else if scale < 0 {
        value *= ten.pow(-scale);
    }
    value
}

impl fmt::Display for Literal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Literal::Integer(digits) => f.write_str(&digits.to_string()),
            Literal::Decimal(text) => f.write_str(text),
        }
    }
}

/// An expression as typed, or an exact answer the device keeps symbolic.
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    /// A number literal.
    Literal(Literal),
    /// A leading minus.
    Neg(Box<Expr>),
    /// `left op right`.
    Bin(BinOp, Box<Expr>, Box<Expr>),
    /// `name(args)`.
    Call(String, Vec<Expr>),
    /// A bare name: a constant, or a variable.
    Name(String),
    /// A list, as the device writes it: `{1, 2, 3}`.
    List(Vec<Expr>),
    /// A matrix, as the device writes it: `[1, 2; 3, 4]`.
    Matrix(Vec<Vec<Expr>>),
}

impl Expr {
    /// A whole number, without going through a literal's text.
    #[must_use]
    pub fn integer(value: i64) -> Self {
        Expr::Literal(Literal::integer(value))
    }

    /// An exact rational, as a division of integer literals when it is not whole.
    #[must_use]
    pub fn rational(value: &BigRational) -> Self {
        if value.is_integer() {
            return Expr::Literal(Literal::Integer(value.numer().clone()));
        }
        Expr::Bin(
            BinOp::Div,
            Box::new(Expr::Literal(Literal::Integer(value.numer().clone()))),
            Box::new(Expr::Literal(Literal::Integer(value.denom().clone()))),
        )
    }

    /// `π`, which the device prints as a name rather than a number.
    #[must_use]
    pub fn pi() -> Self {
        Expr::Name("pi".to_string())
    }

    /// `√inner`.
    #[must_use]
    pub fn square_root(inner: Expr) -> Self {
        Expr::Call("sqrt".to_string(), vec![inner])
    }

    /// Whether this is the literal `1`.
    #[must_use]
    pub fn is_one(&self) -> bool {
        matches!(self, Expr::Literal(Literal::Integer(digits)) if digits.is_one())
    }

    /// Whether this is the literal `0`.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        matches!(self, Expr::Literal(Literal::Integer(digits)) if digits.is_zero())
    }
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_expr(self, f, 0)
    }
}

fn write_expr(expression: &Expr, f: &mut fmt::Formatter<'_>, minimum: u8) -> fmt::Result {
    let level = match expression {
        Expr::Bin(op, ..) => op.precedence(),
        Expr::Neg(_) => 3,
        _ => 0,
    };
    let parenthesised = level != 0 && level < minimum;
    if parenthesised {
        f.write_str("(")?;
    }

    match expression {
        Expr::Bin(op, left, right) => {
            write_expr(left, f, if *op == BinOp::Pow { level + 1 } else { level })?;
            write!(f, " {} ", op.symbol())?;
            write_expr(right, f, if *op == BinOp::Pow { level } else { level + 1 })?;
        }
        Expr::Neg(inner) => {
            f.write_str("-")?;
            write_expr(inner, f, 3)?;
        }
        Expr::Literal(literal) => f.write_str(&literal.to_string())?,
        // The device shows these two as `π` and `√x`, so we print them that way.
        Expr::Name(name) if name == "pi" => f.write_str("π")?,
        Expr::Call(name, args) if name == "sqrt" && args.len() == 1 => {
            f.write_str("√")?;
            let inner = &args[0];
            let needs_parens = matches!(inner, Expr::Bin(..) | Expr::Neg(_));
            if needs_parens {
                f.write_str("(")?;
            }
            write_expr(inner, f, 0)?;
            if needs_parens {
                f.write_str(")")?;
            }
        }
        Expr::Call(name, args) => {
            write!(f, "{name}(")?;
            for (index, arg) in args.iter().enumerate() {
                if index > 0 {
                    f.write_str(", ")?;
                }
                write_expr(arg, f, 0)?;
            }
            f.write_str(")")?;
        }
        Expr::Name(name) => f.write_str(name)?,
        Expr::List(items) => {
            f.write_str("{")?;
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    f.write_str(", ")?;
                }
                write_expr(item, f, 0)?;
            }
            f.write_str("}")?;
        }
        Expr::Matrix(rows) => {
            f.write_str("[")?;
            for (index, row) in rows.iter().enumerate() {
                if index > 0 {
                    f.write_str("; ")?;
                }
                for (position, cell) in row.iter().enumerate() {
                    if position > 0 {
                        f.write_str(", ")?;
                    }
                    write_expr(cell, f, 0)?;
                }
            }
            f.write_str("]")?;
        }
    }

    if parenthesised {
        f.write_str(")")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn printing_keeps_the_grouping_that_parsing_gives_it() {
        let sum = Expr::Bin(
            BinOp::Add,
            Box::new(Expr::integer(3)),
            Box::new(Expr::integer(4)),
        );
        let product = Expr::Bin(BinOp::Mul, Box::new(Expr::integer(2)), Box::new(sum));
        assert_eq!(product.to_string(), "2 * (3 + 4)");
    }

    #[test]
    fn power_and_minus_keep_the_device_reading() {
        let power = Expr::Bin(
            BinOp::Pow,
            Box::new(Expr::integer(2)),
            Box::new(Expr::integer(2)),
        );
        assert_eq!(Expr::Neg(Box::new(power)).to_string(), "-2 ^ 2");
    }

    #[test]
    fn symbols_print_as_the_device_prints_them() {
        assert_eq!(Expr::pi().to_string(), "π");
        assert_eq!(Expr::square_root(Expr::integer(2)).to_string(), "√2");
        assert_eq!(
            Expr::Bin(
                BinOp::Div,
                Box::new(Expr::square_root(Expr::integer(2))),
                Box::new(Expr::integer(2)),
            )
            .to_string(),
            "√2 / 2"
        );
    }

    #[test]
    fn a_list_prints_with_braces_as_the_device_writes_it() {
        let list = Expr::List(vec![Expr::integer(-2), Expr::integer(2)]);
        assert_eq!(list.to_string(), "{-2, 2}");
    }

    #[test]
    fn a_fraction_of_integers_prints_as_itself() {
        let half = BigRational::new(BigInt::from(1), BigInt::from(2));
        assert_eq!(Expr::rational(&half).to_string(), "1 / 2");
        let whole = BigRational::new(BigInt::from(4), BigInt::from(2));
        assert_eq!(Expr::rational(&whole).to_string(), "2");
    }
}
