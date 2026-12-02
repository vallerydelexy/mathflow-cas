//! Evaluation: an expression in, a value out, under the document's settings.
//!
//! The rules that matter here are the device's: exact input stays exact until
//! something in the expression cannot be exact (a transcendental function, a
//! root that does not come out even), and angles follow the document's unit.
//!
//! ```
//! use study_calc_eval::evaluate_str;
//! use study_calc_value::{format, Settings};
//!
//! let value = evaluate_str("sin(30)", &Settings::degrees()).expect("evaluates");
//! assert_eq!(format(&value, &Settings::degrees()), "1/2");
//! ```

#![deny(missing_docs)]

use std::fmt;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{Signed, ToPrimitive};
use study_calc_parse::{parse, BinOp, Expr};
use study_calc_value::{AngleUnit, MathError, Number, NumberMode, Settings};

/// Why an expression has no value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EvalError {
    /// A mathematical impossibility: a zero divisor, a root of a negative.
    Math(MathError),
    /// A name that is not a constant (variables arrive with the store).
    UnknownName(String),
    /// A function the calculator does not have.
    UnknownFunction(String),
    /// A function called with the wrong number of arguments.
    BadArity {
        /// The function's name.
        name: String,
        /// How many arguments it takes.
        expected: usize,
        /// How many were given.
        got: usize,
    },
    /// The input is not valid entry syntax.
    Syntax(String),
    /// The result is past what the calculator can show.
    Overflow,
    /// The device's `"Error: Non-real result"`, e.g. `sqrt(-1)` in Real format.
    NonReal,
    /// A list has no value yet: the list type arrives with P2.
    ListNotSupported,
}

impl fmt::Display for EvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EvalError::Math(MathError::DivisionByZero | MathError::Domain) => f.write_str("undef"),
            EvalError::UnknownName(name) => write!(f, "unknown name: {name}"),
            EvalError::UnknownFunction(name) => write!(f, "unknown function: {name}"),
            EvalError::BadArity {
                name,
                expected,
                got,
            } => {
                write!(f, "{name} takes {expected} argument(s), got {got}")
            }
            EvalError::Syntax(message) => write!(f, "{message}"),
            EvalError::Overflow => f.write_str("overflow"),
            EvalError::NonReal => f.write_str("\"Error: Non-real result\""),
            EvalError::ListNotSupported => f.write_str("lists are not supported yet"),
        }
    }
}

impl std::error::Error for EvalError {}

impl From<MathError> for EvalError {
    fn from(error: MathError) -> Self {
        EvalError::Math(error)
    }
}

/// Reads and evaluates `input` in one step.
pub fn evaluate_str(input: &str, settings: &Settings) -> Result<Number, EvalError> {
    let expression = parse(input).map_err(|error| EvalError::Syntax(error.to_string()))?;
    evaluate(&expression, settings)
}

/// Evaluates a parsed expression under `settings`.
pub fn evaluate(expression: &Expr, settings: &Settings) -> Result<Number, EvalError> {
    let value = evaluate_exact(expression, settings)?;
    let value = match settings.mode {
        NumberMode::Approximate => Number::approx(value.to_f64()),
        NumberMode::Auto | NumberMode::Exact => value,
    };
    // Only a float can be infinite; an exact integer of 3 000 digits is fine.
    if matches!(&value, Number::Approx(number) if !number.is_finite()) {
        return Err(EvalError::Overflow);
    }
    Ok(value)
}

fn evaluate_exact(expression: &Expr, settings: &Settings) -> Result<Number, EvalError> {
    match expression {
        Expr::Literal(literal) => Ok(literal.as_number(settings.mode.reads_decimals_exactly())),
        Expr::Neg(inner) => Ok(evaluate_exact(inner, settings)?.neg()),
        Expr::Bin(op, left, right) => {
            let left = evaluate_exact(left, settings)?;
            let right = evaluate_exact(right, settings)?;
            match op {
                BinOp::Add => Ok(left.add(&right)),
                BinOp::Sub => Ok(left.sub(&right)),
                BinOp::Mul => Ok(left.mul(&right)),
                BinOp::Div => Ok(left.div(&right)?),
                BinOp::Pow => power(&left, &right, settings),
            }
        }
        Expr::Call(name, args) => {
            let values = args
                .iter()
                .map(|arg| evaluate_exact(arg, settings))
                .collect::<Result<Vec<_>, _>>()?;
            call(name, &values, settings)
        }
        Expr::Name(name) => constant(name, settings),
        Expr::List(_) => Err(EvalError::ListNotSupported),
    }
}

/// The largest exponent raised exactly; past it the answer is a float, and a
/// float that overflows is an error rather than a hanging process.
const MAX_EXACT_EXPONENT: i32 = 10_000;

fn power(base: &Number, exponent: &Number, settings: &Settings) -> Result<Number, EvalError> {
    // `2^0.5` in Exact mode is `√2` on the device, not a float.
    if !matches!(settings.mode, NumberMode::Approximate) {
        if let Number::Exact(half) = exponent {
            if half == &BigRational::new(BigInt::from(1), BigInt::from(2)) && base.is_exact() {
                let root = square_root(base, settings)?;
                if matches!(root, Number::Symbolic(_)) {
                    return Ok(root);
                }
            }
        }
    }
    if let Some(integer) = exponent.as_integer() {
        if let Some(exponent) = integer.to_i32() {
            if exponent.abs() > MAX_EXACT_EXPONENT {
                return float_power(base, f64::from(exponent));
            }
            return Ok(base.pow_integer(exponent)?);
        }
        // Too large to raise: fall through to floats.
    }
    float_power(base, exponent.to_f64())
}

fn float_power(base: &Number, exponent: f64) -> Result<Number, EvalError> {
    let base = base.to_f64();
    if base == 0.0 && exponent < 0.0 {
        return Err(EvalError::Math(MathError::DivisionByZero));
    }
    if base < 0.0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    let value = base.powf(exponent);
    if !value.is_finite() {
        return Err(EvalError::Overflow);
    }
    Ok(Number::approx(value))
}

fn constant(name: &str, settings: &Settings) -> Result<Number, EvalError> {
    match name {
        // Measured: Auto and Exact print `π`; only Approximate prints a decimal.
        "pi" => Ok(match settings.mode {
            NumberMode::Approximate => Number::approx(std::f64::consts::PI),
            NumberMode::Auto | NumberMode::Exact => Number::symbolic(Expr::pi()),
        }),
        "e" => Ok(match settings.mode {
            NumberMode::Approximate => Number::approx(std::f64::consts::E),
            NumberMode::Auto | NumberMode::Exact => Number::symbolic(Expr::Name("e".to_string())),
        }),
        other => Err(EvalError::UnknownName(other.to_string())),
    }
}

fn call(name: &str, args: &[Number], settings: &Settings) -> Result<Number, EvalError> {
    let one = |expected: usize| -> Result<(), EvalError> {
        if args.len() == expected {
            Ok(())
        } else {
            Err(EvalError::BadArity {
                name: name.to_string(),
                expected,
                got: args.len(),
            })
        }
    };

    match name {
        "sin" | "cos" | "tan" => {
            one(1)?;
            trig(name, &args[0], settings)
        }
        "sqrt" => {
            one(1)?;
            square_root(&args[0], settings)
        }
        "abs" => {
            one(1)?;
            Ok(args[0].abs())
        }
        other => Err(EvalError::UnknownFunction(other.to_string())),
    }
}

fn square_root(value: &Number, settings: &Settings) -> Result<Number, EvalError> {
    match value {
        Number::Approx(number) => {
            if *number < 0.0 {
                return Err(EvalError::NonReal);
            }
            Ok(Number::approx(number.sqrt()))
        }
        Number::Symbolic(_) => Ok(Number::symbolic(Expr::square_root(value.to_expr()))),
        Number::Exact(rational) => {
            if rational.is_negative() {
                return Err(EvalError::NonReal);
            }
            let numerator = rational.numer().sqrt();
            let denominator = rational.denom().sqrt();
            if &(&numerator * &numerator) == rational.numer()
                && &(&denominator * &denominator) == rational.denom()
            {
                return Ok(Number::rational(BigRational::new(numerator, denominator)));
            }
            // Measured: the device keeps `√2` in Auto and Exact, and prints a
            // decimal only in Approximate mode.
            Ok(match settings.mode {
                NumberMode::Approximate => {
                    Number::approx(rational.to_f64().unwrap_or(f64::NAN).sqrt())
                }
                NumberMode::Auto | NumberMode::Exact => {
                    Number::symbolic(Expr::square_root(value.to_expr()))
                }
            })
        }
    }
}

fn trig(name: &str, value: &Number, settings: &Settings) -> Result<Number, EvalError> {
    // Zero is exact in every unit — but only where the argument was exact, or
    // an approximate zero would lose the dot the device prints.
    if value.is_zero() && value.is_exact() {
        return Ok(Number::integer(if name == "cos" { 1 } else { 0 }));
    }
    if let Some(rational) = value.as_rational() {
        // One table in degrees serves every unit: 400 gradians to the turn.
        let degrees = match settings.angle {
            AngleUnit::Degree => Some(rational.clone()),
            AngleUnit::Gradian => {
                Some(rational * BigRational::new(BigInt::from(9), BigInt::from(10)))
            }
            AngleUnit::Radian => None,
        };
        if let Some(degrees) = degrees {
            if let Some(answered) = exact_degrees(name, &degrees) {
                return answered;
            }
        }
    }
    let radians = to_radians(value.to_f64(), settings.angle);
    let result = match name {
        "sin" => radians.sin(),
        "cos" => radians.cos(),
        _ => radians.tan(),
    };
    if result.is_nan() || result.is_infinite() {
        return Err(EvalError::Math(MathError::Domain));
    }
    Ok(Number::approx(result))
}

fn to_radians(value: f64, angle: AngleUnit) -> f64 {
    match angle {
        AngleUnit::Radian => value,
        AngleUnit::Degree => value.to_radians(),
        // 400 gradians to the turn.
        AngleUnit::Gradian => value * 0.9_f64.to_radians(),
    }
}

/// The exact results for whole degrees, where the device returns a rational
/// instead of a decimal. `Some(Err(..))` means the device answers `undef`.
fn exact_degrees(function: &str, degrees: &BigRational) -> Option<Result<Number, EvalError>> {
    if !degrees.is_integer() {
        return None;
    }
    let whole = degrees.numer().to_i32()?.rem_euclid(360);
    // A tangent pole is undefined, not a huge number.
    if function == "tan" && (whole == 90 || whole == 270) {
        return Some(Err(EvalError::Math(MathError::Domain)));
    }
    let (numerator, denominator) = match (function, whole) {
        ("sin", 0 | 180) => (0, 1),
        ("sin", 30 | 150) => (1, 2),
        ("sin", 210 | 330) => (-1, 2),
        ("sin", 90) => (1, 1),
        ("sin", 270) => (-1, 1),
        ("cos", 0) => (1, 1),
        ("cos", 60 | 300) => (1, 2),
        ("cos", 120 | 240) => (-1, 2),
        ("cos", 90 | 270) => (0, 1),
        ("cos", 180) => (-1, 1),
        ("tan", 0 | 180) => (0, 1),
        ("tan", 45 | 225) => (1, 1),
        ("tan", 135 | 315) => (-1, 1),
        _ => return None,
    };
    Some(Ok(Number::exact(
        i64::from(numerator),
        i64::from(denominator),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use study_calc_value::{format, FloatMode};

    fn shown(input: &str, settings: &Settings) -> String {
        format(&evaluate_str(input, settings).expect("evaluates"), settings)
    }

    #[test]
    fn arithmetic_preserves_exactness() {
        let settings = Settings::default();
        assert_eq!(shown("1/3+1/6", &settings), "1/2");
        assert_eq!(shown("2(3+4)", &settings), "14");
        assert_eq!(shown("2^3^2", &settings), "512");
        assert_eq!(shown("-2^2", &settings), "-4");
        assert_eq!(shown("(-2)^2", &settings), "4");
        assert_eq!(shown("2^-3", &settings), "1/8");
    }

    #[test]
    fn decimals_follow_the_calculation_mode() {
        // Measured on the device: Auto keeps a decimal, Exact reads it exactly.
        let auto = Settings::default();
        assert_eq!(shown("1.5", &auto), "1.5");
        assert_eq!(shown("0.1+0.2", &auto), "0.3");
        assert_eq!(shown("1.5-3/2", &auto), "0.");

        let exact = Settings {
            mode: NumberMode::Exact,
            ..Settings::default()
        };
        assert_eq!(shown("1.5", &exact), "3/2");
        assert_eq!(shown("0.1+0.2", &exact), "3/10");
        assert_eq!(shown("1.5-3/2", &exact), "0");
    }

    #[test]
    fn approximate_mode_approximates_even_integers() {
        let settings = Settings::approximate();
        assert_eq!(shown("2*3", &settings), "6.");
        assert_eq!(shown("1/3", &settings), "0.333333333333");
        assert_eq!(shown("pi", &settings), "3.14159265359");
    }

    #[test]
    fn exact_trigonometry_in_degrees() {
        let settings = Settings::degrees();
        assert_eq!(shown("sin(30)", &settings), "1/2");
        assert_eq!(shown("cos(60)", &settings), "1/2");
        assert_eq!(shown("tan(45)", &settings), "1");
        assert_eq!(shown("sin(180)", &settings), "0");
        assert_eq!(shown("cos(180)", &settings), "-1");
        assert_eq!(shown("sin(390)", &settings), "1/2");
    }

    #[test]
    fn other_angles_fall_back_to_decimals() {
        let settings = Settings::degrees();
        assert_eq!(shown("sin(45)", &settings), "0.707106781187");
    }

    #[test]
    fn roots_are_exact_when_they_come_out_even() {
        let settings = Settings::default();
        assert_eq!(shown("sqrt(16)", &settings), "4");
        assert_eq!(shown("sqrt(9/4)", &settings), "3/2");
        // Measured: the device prints the quoted text, not a number.
        assert_eq!(
            evaluate_str("sqrt(-1)", &settings).unwrap_err().to_string(),
            "\"Error: Non-real result\""
        );
    }

    #[test]
    fn tangent_poles_are_undefined() {
        let settings = Settings::degrees();
        for input in ["tan(90)", "tan(270)", "tan(450)", "tan(-90)"] {
            assert_eq!(
                evaluate_str(input, &settings),
                Err(EvalError::Math(MathError::Domain)),
                "{input}"
            );
        }
    }

    #[test]
    fn gradians_normalize_to_degrees() {
        let settings = Settings {
            angle: AngleUnit::Gradian,
            ..Settings::default()
        };
        // 100 gradians is a quarter turn.
        assert_eq!(shown("sin(100)", &settings), "1");
        assert_eq!(shown("sin(300)", &settings), "-1");
        assert_eq!(shown("sin(200)", &settings), "0");
        assert_eq!(shown("cos(200)", &settings), "-1");
    }

    #[test]
    fn an_approximate_zero_keeps_its_dot() {
        let settings = Settings::default();
        // A zero that came from decimals keeps the dot the device prints.
        assert_eq!(shown("sin(1.5-1.5)", &settings), "0.");
        // An exact zero stays exact, and pi^0 is exactly one.
        assert_eq!(shown("sin(0)", &settings), "0");
        assert_eq!(shown("pi^0", &settings), "1");
    }

    #[test]
    fn approximate_mode_forces_decimals() {
        let settings = Settings::approximate();
        assert_eq!(shown("1/3", &settings), "0.333333333333");
        assert_eq!(shown("2+2", &settings), "4.");
    }

    #[test]
    fn division_by_zero_is_reported() {
        let settings = Settings::default();
        assert_eq!(
            evaluate_str("1/0", &settings),
            Err(EvalError::Math(MathError::DivisionByZero))
        );
    }

    #[test]
    fn fix_and_sci_apply_to_approximations() {
        let settings = Settings {
            mode: NumberMode::Approximate,
            float: FloatMode::Fix(2),
            ..Settings::default()
        };
        assert_eq!(shown("pi", &settings), "3.14");

        let settings = Settings {
            mode: NumberMode::Approximate,
            float: FloatMode::Sci(3),
            ..Settings::default()
        };
        assert_eq!(shown("pi", &settings), "3.142E0");
    }

    #[test]
    fn symbols_are_printed_where_the_device_prints_them() {
        let pi = format(&Number::symbolic(Expr::pi()), &Settings::default());
        let root2 = format(
            &Number::symbolic(Expr::square_root(Expr::integer(2))),
            &Settings::default(),
        );

        let auto = Settings::default();
        assert_eq!(shown("pi", &auto), pi);
        assert_eq!(shown("sqrt(2)", &auto), root2);
        assert_eq!(shown("sqrt(16)", &auto), "4");

        let exact = Settings {
            mode: NumberMode::Exact,
            ..Settings::default()
        };
        assert_eq!(shown("2^0.5", &exact), root2);

        // Approximate is the one mode that turns them into decimals.
        let approximate = Settings::approximate();
        assert_eq!(shown("sqrt(2)", &approximate), "1.41421356237");
        assert_eq!(shown("pi", &approximate), "3.14159265359");
    }

    #[test]
    fn unknown_names_and_functions_are_reported() {
        let settings = Settings::default();
        assert!(matches!(
            evaluate_str("nope(1)", &settings),
            Err(EvalError::UnknownFunction(_))
        ));
        assert!(matches!(
            evaluate_str("x+1", &settings),
            Err(EvalError::UnknownName(_))
        ));
    }
}
