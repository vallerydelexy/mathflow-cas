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
use study_calc_cas::{Answer, Cas, Command, Request};
use study_calc_parse::{parse, BinOp, Expr};
use study_calc_value::{AngleUnit, ComplexFormat, MathError, Number, NumberMode, Settings};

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
    /// A function was given a value of the wrong kind (a non-integer factorial).
    NotAWholeNumber(String),
    /// A list function was given something that is not a list.
    NotAList(String),
    /// A unit symbol the calculator does not know.
    UnknownUnit(String),
    /// A matrix function was given something that is not a matrix.
    NotAMatrix(String),
    /// A command was typed without the argument it needs.
    LexicalError,
    /// The algebra system refused or failed.
    Cas(String),
    /// Two units whose dimensions do not match.
    IncompatibleUnits(String, String),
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
            EvalError::NotAWholeNumber(name) => {
                write!(f, "{name} needs whole numbers")
            }
            EvalError::NotAList(name) => write!(f, "{name} needs a list"),
            EvalError::UnknownUnit(name) => write!(f, "unknown unit: {name}"),
            EvalError::NotAMatrix(name) => write!(f, "{name} needs a matrix"),
            EvalError::LexicalError => f.write_str("that command needs an argument"),
            EvalError::Cas(message) => f.write_str(message),
            EvalError::IncompatibleUnits(a, b) => {
                write!(f, "incompatible units: {a} and {b}")
            }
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

/// Parses `input` and evaluates it, letting an algebra system answer the commands
/// it offers: `factor(x^2-1)`, `solve(x^2-4=0)` and the calculus signs.
pub fn evaluate_input(
    input: &str,
    settings: &Settings,
    system: &mut dyn Cas,
) -> Result<Number, EvalError> {
    let expression = parse(input).map_err(|error| EvalError::Syntax(error.to_string()))?;
    evaluate_with(&expression, settings, system)
}

/// Evaluates with an algebra system on hand, so `factor(x^2-1)` typed at the
/// entry line works like the device's menu command.
///
/// Only a command at the top of the expression goes to the CAS, which is how the
/// device works too; the CAS's own answer becomes a value or a symbol.
pub fn evaluate_with(
    expression: &Expr,
    settings: &Settings,
    system: &mut dyn Cas,
) -> Result<Number, EvalError> {
    if let Expr::Call(name, args) = expression {
        if let Some(command) = cas_command(name) {
            let text: Vec<String> = args.iter().map(ToString::to_string).collect();
            // `lim(f, x, a)` carries a point instead of bounds.
            if command == Command::Limit {
                let input = text.first().cloned().unwrap_or_default();
                let variable = text.get(1).cloned().unwrap_or_else(|| "x".to_string());
                let point = text.get(2).cloned().unwrap_or_else(|| "0".to_string());
                let request = Request {
                    command,
                    input: &input,
                    variable: Some(variable.as_str()),
                    bounds: None,
                    point: Some(point.as_str()),
                };
                return match system.run(request) {
                    Ok(Answer::Value(value)) => Ok(value),
                    Ok(Answer::Symbolic(symbol)) => Ok(Number::Symbolic(Box::new(symbol))),
                    Err(error) => Err(EvalError::Cas(error.to_string())),
                };
            }
            let (input, variable, low, high) = match (command.takes_variable(), text.len()) {
                // A definite integral or a sum names its bounds.
                (true, 4) => (
                    text[0].clone(),
                    text[1].clone(),
                    Some(text[2].clone()),
                    Some(text[3].clone()),
                ),
                (true, 2..=3) => (text[0].clone(), text[1].clone(), None, None),
                (true, _) => (
                    text.first().cloned().unwrap_or_default(),
                    "x".to_string(),
                    None,
                    None,
                ),
                (false, _) => (
                    text.first().cloned().unwrap_or_default(),
                    String::new(),
                    None,
                    None,
                ),
            };
            let bounds = match (low.as_deref(), high.as_deref()) {
                (Some(low), Some(high)) => Some((low, high)),
                _ => None,
            };
            let request = Request {
                command,
                input: &input,
                variable: if command.takes_variable() {
                    Some(variable.as_str())
                } else {
                    None
                },
                bounds,
                point: None,
            };
            return match system.run(request) {
                Ok(Answer::Value(value)) => Ok(value),
                Ok(Answer::Symbolic(symbol)) => Ok(Number::Symbolic(Box::new(symbol))),
                Err(error) => Err(EvalError::Cas(error.to_string())),
            };
        }
    }
    evaluate(expression, settings)
}

/// The command a typed name asks the CAS for, when it is one.
fn cas_command(name: &str) -> Option<Command> {
    // The device's calculus signs are their commands, whatever the evaluator has.
    match name {
        "∫" => return Some(Command::Integrate),
        "Σ" | "∑" => return Some(Command::Sum),
        "∏" | "Π" => return Some(Command::Product),
        _ => {}
    }
    // A bare name routes to the CAS only when the evaluator has no such function,
    // so `sum(list)` stays the list function and `factor(x)` goes to Giac.
    Command::ALL
        .iter()
        .copied()
        .find(|command| command.name() == name)
        .filter(|_| function(name).is_none())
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
                BinOp::Add | BinOp::Sub => {
                    if let (Some(a), Some(b)) = (left.as_quantity(), right.as_quantity()) {
                        if a.unit.dims != b.unit.dims {
                            return Err(EvalError::IncompatibleUnits(
                                a.unit.to_string(),
                                b.unit.to_string(),
                            ));
                        }
                    }
                    if *op == BinOp::Add {
                        Ok(left.add(&right))
                    } else {
                        Ok(left.sub(&right))
                    }
                }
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
        Expr::List(items) => items
            .iter()
            .map(|item| evaluate_exact(item, settings))
            .collect::<Result<Vec<_>, _>>()
            .map(Number::List),
        Expr::Matrix(rows) => {
            let mut evaluated = Vec::with_capacity(rows.len());
            for row in rows {
                evaluated.push(
                    row.iter()
                        .map(|cell| evaluate_exact(cell, settings))
                        .collect::<Result<Vec<_>, _>>()?,
                );
            }
            study_calc_value::Matrix::new(evaluated)
                .map(|matrix| Number::Matrix(Box::new(matrix)))
                .map_err(EvalError::Math)
        }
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
        // Measured: with Real or Complex Format = Real, a non-real answer is an
        // error; with Rectangular it is `i`.
        // `10_m` is ten times the metre: a unit is a value like any other.
        unit if unit.starts_with('_') => match study_calc_value::unit::unit(&unit[1..]) {
            Some(found) => Ok(Number::Quantity(Box::new(study_calc_value::Quantity::new(
                Number::integer(1),
                found,
            )))),
            None => Err(EvalError::UnknownUnit(unit.to_string())),
        },
        "i" => match settings.complex {
            ComplexFormat::Real => Err(EvalError::NonReal),
            ComplexFormat::Rectangular | ComplexFormat::Polar => {
                Ok(Number::Complex(Box::new(study_calc_value::Complex::i())))
            }
        },
        other => Err(EvalError::UnknownName(other.to_string())),
    }
}

/// How many arguments a function takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arity {
    /// Exactly this many.
    Fixed(usize),
    /// Between these two, inclusive.
    Range(usize, usize),
    /// This many or more.
    AtLeast(usize),
}

impl Arity {
    fn accepts(self, count: usize) -> bool {
        match self {
            Arity::Fixed(expected) => count == expected,
            Arity::Range(low, high) => (low..=high).contains(&count),
            Arity::AtLeast(low) => count >= low,
        }
    }

    /// The number the error message names: the expected one, or the lowest.
    fn expected(self) -> usize {
        match self {
            Arity::Fixed(expected) | Arity::Range(expected, _) | Arity::AtLeast(expected) => {
                expected
            }
        }
    }
}

/// One entry of the function library.
pub struct Function {
    /// The name the device uses.
    pub name: &'static str,
    /// How many arguments it takes.
    pub arity: Arity,
    /// What it computes under the document's settings.
    pub eval: fn(&[Number], &Settings) -> Result<Number, EvalError>,
}

/// The library, in the device's menu families.
pub const FUNCTIONS: &[Function] = &[
    // Trigonometry.
    Function {
        name: "sin",
        arity: Arity::Fixed(1),
        eval: |a, s| trig("sin", &a[0], s),
    },
    Function {
        name: "cos",
        arity: Arity::Fixed(1),
        eval: |a, s| trig("cos", &a[0], s),
    },
    Function {
        name: "tan",
        arity: Arity::Fixed(1),
        eval: |a, s| trig("tan", &a[0], s),
    },
    Function {
        name: "asin",
        arity: Arity::Fixed(1),
        eval: |a, s| inverse_trig("asin", &a[0], s),
    },
    Function {
        name: "acos",
        arity: Arity::Fixed(1),
        eval: |a, s| inverse_trig("acos", &a[0], s),
    },
    Function {
        name: "atan",
        arity: Arity::Fixed(1),
        eval: |a, s| inverse_trig("atan", &a[0], s),
    },
    Function {
        name: "sinh",
        arity: Arity::Fixed(1),
        eval: |a, _| approximate(a[0].to_f64().sinh()),
    },
    Function {
        name: "cosh",
        arity: Arity::Fixed(1),
        eval: |a, _| approximate(a[0].to_f64().cosh()),
    },
    Function {
        name: "tanh",
        arity: Arity::Fixed(1),
        eval: |a, _| approximate(a[0].to_f64().tanh()),
    },
    // Powers, roots, logarithms.
    Function {
        name: "sqrt",
        arity: Arity::Fixed(1),
        eval: |a, s| square_root(&a[0], s),
    },
    Function {
        name: "exp",
        arity: Arity::Fixed(1),
        eval: |a, _| approximate(a[0].to_f64().exp()),
    },
    Function {
        name: "ln",
        arity: Arity::Fixed(1),
        eval: |a, _| logarithm(&a[0], std::f64::consts::E),
    },
    Function {
        name: "log",
        arity: Arity::Range(1, 2),
        eval: |a, _| {
            let base = if a.len() == 2 { a[1].to_f64() } else { 10.0 };
            logarithm(&a[0], base)
        },
    },
    // Rounding and signs.
    Function {
        name: "floor",
        arity: Arity::Fixed(1),
        eval: |a, _| integer_like(&a[0], floor_rational),
    },
    Function {
        name: "ceil",
        arity: Arity::Fixed(1),
        eval: |a, _| integer_like(&a[0], ceil_rational),
    },
    Function {
        name: "round",
        arity: Arity::Fixed(1),
        eval: |a, _| integer_like(&a[0], round_rational),
    },
    Function {
        name: "sign",
        arity: Arity::Fixed(1),
        eval: |a, _| {
            if a[0].is_zero() {
                Ok(Number::integer(0))
            } else if a[0].to_f64() < 0.0 {
                Ok(Number::integer(-1))
            } else {
                Ok(Number::integer(1))
            }
        },
    },
    // Number theory, exact where it can be.
    Function {
        name: "mod",
        arity: Arity::Fixed(2),
        eval: |a, _| modulus(&a[0], &a[1]),
    },
    Function {
        name: "gcd",
        arity: Arity::AtLeast(2),
        eval: |a, _| greatest_common_divisor(a),
    },
    Function {
        name: "lcm",
        arity: Arity::AtLeast(2),
        eval: |a, _| least_common_multiple(a),
    },
    Function {
        name: "factorial",
        arity: Arity::Fixed(1),
        eval: |a, _| factorial(&a[0]),
    },
    Function {
        name: "gamma",
        arity: Arity::Fixed(1),
        eval: |a, _| gamma_of(&a[0]),
    },
    Function {
        name: "variance",
        arity: Arity::Fixed(1),
        eval: |a, _| variance_of(&a[0]),
    },
    Function {
        name: "poissonPdf",
        arity: Arity::Fixed(2),
        eval: |a, _| poisson_probability(a),
    },
    Function {
        name: "geometricPdf",
        arity: Arity::Fixed(2),
        eval: |a, _| geometric_probability(a),
    },
    Function {
        name: "nCr",
        arity: Arity::Fixed(2),
        eval: |a, _| combinations(&a[0], &a[1]),
    },
    Function {
        name: "nPr",
        arity: Arity::Fixed(2),
        eval: |a, _| permutations(&a[0], &a[1]),
    },
    // Lists of arguments.
    Function {
        name: "min",
        arity: Arity::AtLeast(1),
        eval: |a, _| extreme(a, false),
    },
    Function {
        name: "max",
        arity: Arity::AtLeast(1),
        eval: |a, _| extreme(a, true),
    },
    Function {
        name: "conj",
        arity: Arity::Fixed(1),
        eval: |a, _| conjugate(&a[0]),
    },
    Function {
        name: "real",
        arity: Arity::Fixed(1),
        eval: |a, _| real_part(&a[0]),
    },
    Function {
        name: "imag",
        arity: Arity::Fixed(1),
        eval: |a, _| imaginary_part(&a[0]),
    },
    Function {
        name: "arg",
        arity: Arity::Fixed(1),
        eval: |a, s| argument(&a[0], s),
    },
    Function {
        name: "abs",
        arity: Arity::Fixed(1),
        eval: |a, _| magnitude(&a[0]),
    },
    Function {
        name: "dim",
        arity: Arity::Fixed(1),
        eval: |a, _| dimension(&a[0]),
    },
    Function {
        name: "sum",
        arity: Arity::Fixed(1),
        eval: |a, _| total(&a[0]),
    },
    Function {
        name: "product",
        arity: Arity::Fixed(1),
        eval: |a, _| product_of(&a[0]),
    },
    Function {
        name: "mean",
        arity: Arity::Fixed(1),
        eval: |a, _| mean(&a[0]),
    },
    Function {
        name: "median",
        arity: Arity::Fixed(1),
        eval: |a, _| median(&a[0]),
    },
    Function {
        name: "stdev",
        arity: Arity::Fixed(1),
        eval: |a, _| standard_deviation(&a[0]),
    },
    Function {
        name: "det",
        arity: Arity::Fixed(1),
        eval: |a, _| determinant(&a[0]),
    },
    Function {
        name: "transpose",
        arity: Arity::Fixed(1),
        eval: |a, _| transpose(&a[0]),
    },
    Function {
        name: "identity",
        arity: Arity::Fixed(1),
        eval: |a, _| identity(&a[0]),
    },
    Function {
        name: "inv",
        arity: Arity::Fixed(1),
        eval: |a, _| inverse(&a[0]),
    },
    Function {
        name: "rref",
        arity: Arity::Fixed(1),
        eval: |a, _| row_reduced(&a[0]),
    },
    Function {
        name: "normPdf",
        arity: Arity::Range(1, 3),
        eval: |a, _| normal_density(a),
    },
    Function {
        name: "normCdf",
        arity: Arity::Range(1, 4),
        eval: |a, _| normal_probability(a),
    },
    Function {
        name: "binomPdf",
        arity: Arity::Fixed(3),
        eval: |a, _| binomial_probability(a),
    },
    Function {
        name: "invNorm",
        arity: Arity::Range(1, 3),
        eval: |a, _| inverse_normal(a),
    },
    Function {
        name: "chi2Cdf",
        arity: Arity::Fixed(2),
        eval: |a, _| chi_square_probability(a),
    },
    Function {
        name: "tcdf",
        arity: Arity::Fixed(2),
        eval: |a, _| student_probability(a),
    },
    Function {
        name: "sortA",
        arity: Arity::Fixed(1),
        eval: |a, _| sort_ascending(&a[0]),
    },
    Function {
        name: "augment",
        arity: Arity::Fixed(2),
        eval: |a, _| augment_values(&a[0], &a[1]),
    },
    Function {
        name: "LinReg",
        arity: Arity::Fixed(2),
        eval: |a, _| linear_regression(&a[0], &a[1]),
    },
    Function {
        name: "QuadReg",
        arity: Arity::Fixed(2),
        eval: |a, _| quadratic_regression(&a[0], &a[1]),
    },
    Function {
        name: "ExpReg",
        arity: Arity::Fixed(2),
        eval: |a, _| exponential_regression(&a[0], &a[1]),
    },
];

/// The library entry called `name`.
#[must_use]
pub fn function(name: &str) -> Option<&'static Function> {
    FUNCTIONS.iter().find(|entry| entry.name == name)
}

/// Every name the library offers.
#[must_use]
pub fn function_names() -> Vec<&'static str> {
    FUNCTIONS.iter().map(|entry| entry.name).collect()
}

fn call(name: &str, args: &[Number], settings: &Settings) -> Result<Number, EvalError> {
    let entry = function(name).ok_or_else(|| EvalError::UnknownFunction(name.to_string()))?;
    // A symbol in the arguments has no float to work from: keep the call as a
    // symbol. `ln(e)` is `1` only after the CAS simplifies it, not here.
    if args.iter().any(|arg| arg.as_symbolic().is_some()) {
        return Ok(Number::symbolic(Expr::Call(
            name.to_string(),
            args.iter().map(Number::to_expr).collect(),
        )));
    }
    if !entry.arity.accepts(args.len()) {
        return Err(EvalError::BadArity {
            name: name.to_string(),
            expected: entry.arity.expected(),
            got: args.len(),
        });
    }
    (entry.eval)(args, settings)
}

/// A float result, refusing the infinities and NaNs the device shows as `undef`
/// or as an error.
fn approximate(value: f64) -> Result<Number, EvalError> {
    if !value.is_finite() {
        return Err(EvalError::Math(MathError::Domain));
    }
    Ok(Number::approx(value))
}

/// A whole result: exact when the input was exact, approximate otherwise.
fn integer_like(value: &Number, pick: fn(&BigRational) -> BigInt) -> Result<Number, EvalError> {
    match value {
        Number::Exact(rational) => Ok(Number::rational(BigRational::from_integer(pick(rational)))),
        other => approximate(other.to_f64()),
    }
}

fn floor_rational(rational: &BigRational) -> BigInt {
    num_integer::Integer::div_floor(rational.numer(), rational.denom())
}

fn ceil_rational(rational: &BigRational) -> BigInt {
    -num_integer::Integer::div_floor(&-rational.numer(), rational.denom())
}

/// Half away from zero, as the device rounds.
fn round_rational(rational: &BigRational) -> BigInt {
    let half = BigRational::new(BigInt::from(1), BigInt::from(2));
    if rational.is_negative() {
        -floor_rational(&(-rational.clone() + half))
    } else {
        floor_rational(&(rational.clone() + half))
    }
}

fn inverse_trig(name: &str, value: &Number, settings: &Settings) -> Result<Number, EvalError> {
    let argument = value.to_f64();
    if !(-1.0..=1.0).contains(&argument) && name != "atan" {
        return Err(EvalError::Math(MathError::Domain));
    }
    let radians = match name {
        "asin" => argument.asin(),
        "acos" => argument.acos(),
        _ => argument.atan(),
    };
    let degrees = match settings.angle {
        AngleUnit::Radian => radians,
        AngleUnit::Degree => radians.to_degrees(),
        AngleUnit::Gradian => radians.to_degrees() / 0.9,
    };
    approximate(degrees)
}

fn logarithm(value: &Number, base: f64) -> Result<Number, EvalError> {
    let argument = value.to_f64();
    if argument <= 0.0 || base <= 0.0 || base == 1.0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    approximate(argument.log(base))
}

/// `a mod b`, the non-negative remainder.
fn modulus(a: &Number, b: &Number) -> Result<Number, EvalError> {
    if b.is_zero() {
        return Err(EvalError::Math(MathError::DivisionByZero));
    }
    if let (Number::Exact(a), Number::Exact(b)) = (a, b) {
        let quotient = (a / b).floor();
        return Ok(Number::rational(a - b * quotient));
    }
    let (a, b) = (a.to_f64(), b.to_f64());
    approximate(a - b * (a / b).floor())
}

fn as_exact_integer(value: &Number, name: &str) -> Result<num_bigint::BigInt, EvalError> {
    value
        .as_integer()
        .ok_or_else(|| EvalError::NotAWholeNumber(name.to_string()))
}

fn greatest_common_divisor(args: &[Number]) -> Result<Number, EvalError> {
    let mut result = as_exact_integer(&args[0], "gcd")?;
    for argument in &args[1..] {
        let next = as_exact_integer(argument, "gcd")?;
        result = num_integer::Integer::gcd(&result, &next);
    }
    Ok(Number::rational(BigRational::from_integer(result)))
}

fn least_common_multiple(args: &[Number]) -> Result<Number, EvalError> {
    let mut result = as_exact_integer(&args[0], "lcm")?;
    for argument in &args[1..] {
        let next = as_exact_integer(argument, "lcm")?;
        result = num_integer::Integer::lcm(&result, &next);
    }
    Ok(Number::rational(BigRational::from_integer(result)))
}

/// `Γ(x)`: exact `(x-1)!` for a whole number, Lanczos otherwise.
fn gamma_of(value: &Number) -> Result<Number, EvalError> {
    if let Some(whole) = value.as_integer() {
        if whole > num_bigint::BigInt::from(0) {
            if let Some(shifted) = whole.to_u32() {
                if shifted <= 1_000 {
                    let below = Number::integer(i64::from(shifted - 1));
                    return factorial(&below);
                }
            }
        }
    }
    approximate(study_calc_value::stats::gamma(value.to_f64()))
}

/// The sample variance, matching `stdev`'s convention.
fn variance_of(value: &Number) -> Result<Number, EvalError> {
    let items = as_list(value, "variance")?;
    if items.len() < 2 {
        return Err(EvalError::Math(MathError::Domain));
    }
    let average = mean(value)?.to_f64();
    let sum: f64 = items
        .iter()
        .map(|item| (item.to_f64() - average).powi(2))
        .sum();
    approximate(sum / (items.len() - 1) as f64)
}

/// `poissonPdf(λ, k)`.
fn poisson_probability(args: &[Number]) -> Result<Number, EvalError> {
    let lambda = args[0].to_f64();
    let successes = as_exact_integer(&args[1], "poissonPdf")?
        .to_u64()
        .ok_or(EvalError::Math(MathError::Domain))?;
    if lambda < 0.0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    let factorial: f64 = (1..=successes.max(1)).map(|step| step as f64).product();
    approximate((-lambda).exp() * lambda.powi(successes as i32) / factorial)
}

/// `geometricPdf(p, k)`: the chance the first success is the `k`th trial.
fn geometric_probability(args: &[Number]) -> Result<Number, EvalError> {
    let probability = args[0].to_f64();
    let trial = as_exact_integer(&args[1], "geometricPdf")?
        .to_u64()
        .ok_or(EvalError::Math(MathError::Domain))?;
    if !(0.0..=1.0).contains(&probability) || trial == 0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    approximate((1.0 - probability).powi((trial - 1) as i32) * probability)
}

fn factorial(value: &Number) -> Result<Number, EvalError> {
    let count = as_exact_integer(value, "factorial")?.to_u32();
    let Some(count) = count else {
        return Err(EvalError::Math(MathError::Domain));
    };
    if count > 1_000 {
        return Err(EvalError::Overflow);
    }
    let mut product = num_bigint::BigInt::from(1);
    for step in 2..=count {
        product *= num_bigint::BigInt::from(step);
    }
    Ok(Number::rational(BigRational::from_integer(product)))
}

fn combinations(n: &Number, r: &Number) -> Result<Number, EvalError> {
    let n = as_exact_integer(n, "nCr")?;
    let r = as_exact_integer(r, "nCr")?;
    if r < num_bigint::BigInt::from(0) || r > n {
        return Ok(Number::integer(0));
    }
    let mut result = num_bigint::BigInt::from(1);
    let mut step = num_bigint::BigInt::from(0);
    while step < r {
        result = result * (&n - &step) / (&step + 1);
        step += 1;
    }
    Ok(Number::rational(BigRational::from_integer(result)))
}

fn permutations(n: &Number, r: &Number) -> Result<Number, EvalError> {
    let n = as_exact_integer(n, "nPr")?;
    let r = as_exact_integer(r, "nPr")?;
    if r < num_bigint::BigInt::from(0) || r > n {
        return Ok(Number::integer(0));
    }
    let mut result = num_bigint::BigInt::from(1);
    let mut step = num_bigint::BigInt::from(0);
    while step < r {
        result *= &n - &step;
        step += 1;
    }
    Ok(Number::rational(BigRational::from_integer(result)))
}

/// `sortA(list)`: the values in ascending order.
fn sort_ascending(value: &Number) -> Result<Number, EvalError> {
    let mut items = as_list(value, "sortA")?.to_vec();
    items.sort_by(|a, b| a.to_f64().total_cmp(&b.to_f64()));
    Ok(Number::List(items))
}

/// `augment(list, list)`: the two lists joined end to end.
fn augment_values(first: &Number, second: &Number) -> Result<Number, EvalError> {
    let mut items = as_list(first, "augment")?.to_vec();
    items.extend(as_list(second, "augment")?.iter().cloned());
    Ok(Number::List(items))
}

/// The shared least-squares plumbing: the design matrix column count and the
/// normal equations solved by Gaussian elimination.
#[allow(clippy::needless_range_loop)]
fn least_squares(design: Vec<Vec<f64>>, values: &[f64]) -> Result<Vec<f64>, EvalError> {
    let columns = design.first().map_or(0, Vec::len);
    if columns == 0 || values.len() != design.len() {
        return Err(EvalError::Math(MathError::Domain));
    }
    // Normal equations: (AᵀA) b = Aᵀy.
    let mut matrix = vec![vec![0.0; columns + 1]; columns];
    for (row, target) in design.iter().zip(values) {
        for i in 0..columns {
            for j in 0..columns {
                matrix[i][j] += row[i] * row[j];
            }
            matrix[i][columns] += row[i] * target;
        }
    }
    // Gaussian elimination with partial pivoting.
    for column in 0..columns {
        let pivot = (column..columns)
            .max_by(|a, b| {
                matrix[*a][column]
                    .abs()
                    .total_cmp(&matrix[*b][column].abs())
            })
            .unwrap_or(column);
        if matrix[pivot][column].abs() < 1e-12 {
            return Err(EvalError::Math(MathError::Domain));
        }
        matrix.swap(pivot, column);
        let divisor = matrix[column][column];
        for cell in matrix[column].iter_mut().skip(column) {
            *cell /= divisor;
        }
        for other in 0..columns {
            if other == column {
                continue;
            }
            let factor = matrix[other][column];
            if factor != 0.0 {
                for inner in column..=columns {
                    matrix[other][inner] -= factor * matrix[column][inner];
                }
            }
        }
    }
    Ok((0..columns).map(|index| matrix[index][columns]).collect())
}

fn pairs(x: &Number, y: &Number, name: &str) -> Result<(Vec<f64>, Vec<f64>), EvalError> {
    let xs: Vec<f64> = as_list(x, name)?.iter().map(Number::to_f64).collect();
    let ys: Vec<f64> = as_list(y, name)?.iter().map(Number::to_f64).collect();
    if xs.len() != ys.len() || xs.len() < 2 {
        return Err(EvalError::Math(MathError::Domain));
    }
    Ok((xs, ys))
}

/// `LinReg(xs, ys)` → `{a, b, r², …}` as the device's regression reports them.
fn linear_regression(x: &Number, y: &Number) -> Result<Number, EvalError> {
    let (xs, ys) = pairs(x, y, "LinReg")?;
    let count = xs.len() as f64;
    let mean_x = xs.iter().sum::<f64>() / count;
    let mean_y = ys.iter().sum::<f64>() / count;
    let covariance: f64 = xs
        .iter()
        .zip(&ys)
        .map(|(x, y)| (x - mean_x) * (y - mean_y))
        .sum();
    let variance: f64 = xs.iter().map(|x| (x - mean_x).powi(2)).sum();
    if variance == 0.0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    let slope = covariance / variance;
    let intercept = mean_y - slope * mean_x;
    // r² from the residuals.
    let total: f64 = ys.iter().map(|y| (y - mean_y).powi(2)).sum();
    let residual: f64 = xs
        .iter()
        .zip(&ys)
        .map(|(x, y)| (y - (intercept + slope * x)).powi(2))
        .sum();
    let r_squared = if total == 0.0 {
        1.0
    } else {
        1.0 - residual / total
    };
    Ok(Number::List(vec![
        Number::approx(slope),
        Number::approx(intercept),
        Number::approx(r_squared),
    ]))
}

/// `QuadReg(xs, ys)` → `{a, b, c, r²}` for `y = a x² + b x + c`.
fn quadratic_regression(x: &Number, y: &Number) -> Result<Number, EvalError> {
    let (xs, ys) = pairs(x, y, "QuadReg")?;
    if xs.len() < 3 {
        return Err(EvalError::Math(MathError::Domain));
    }
    let design: Vec<Vec<f64>> = xs.iter().map(|x| vec![x * x, *x, 1.0]).collect();
    let coefficients = least_squares(design, &ys)?;
    Ok(Number::List(vec![
        Number::approx(coefficients[0]),
        Number::approx(coefficients[1]),
        Number::approx(coefficients[2]),
    ]))
}

/// `ExpReg(xs, ys)` → `{a, b}` for `y = a·b^x`, by fitting `ln y`.
fn exponential_regression(x: &Number, y: &Number) -> Result<Number, EvalError> {
    let (xs, ys) = pairs(x, y, "ExpReg")?;
    if ys.iter().any(|value| *value <= 0.0) {
        return Err(EvalError::Math(MathError::Domain));
    }
    let logs: Vec<f64> = ys.iter().map(|value| value.ln()).collect();
    let design: Vec<Vec<f64>> = xs.iter().map(|x| vec![*x, 1.0]).collect();
    let coefficients = least_squares(design, &logs)?;
    Ok(Number::List(vec![
        Number::approx(coefficients[1].exp()),
        Number::approx(coefficients[0].exp()),
    ]))
}

/// `normPdf(x[, μ, σ])`: the standard normal density when the moments are left
/// out, as the device does.
fn normal_density(args: &[Number]) -> Result<Number, EvalError> {
    let x = args[0].to_f64();
    let mean = args.get(1).map_or(0.0, Number::to_f64);
    let deviation = args.get(2).map_or(1.0, Number::to_f64);
    if deviation <= 0.0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    approximate(study_calc_value::stats::normal_pdf(x, mean, deviation))
}

/// `normCdf(low, high[, μ, σ])` is the device's form; with one argument it is
/// `P(X ≤ x)`.
fn normal_probability(args: &[Number]) -> Result<Number, EvalError> {
    let stats = study_calc_value::stats::normal_cdf;
    match args.len() {
        1 => approximate(stats(args[0].to_f64(), 0.0, 1.0)),
        2 => approximate(stats(args[1].to_f64(), 0.0, 1.0)),
        _ => {
            let low = args[0].to_f64();
            let high = args[1].to_f64();
            let mean = args[2].to_f64();
            let deviation = args.get(3).map_or(1.0, Number::to_f64);
            if deviation <= 0.0 {
                return Err(EvalError::Math(MathError::Domain));
            }
            approximate(stats(high, mean, deviation) - stats(low, mean, deviation))
        }
    }
}

/// `invNorm(area[, μ, σ])`: the value the curve leaves that much area below.
fn inverse_normal(args: &[Number]) -> Result<Number, EvalError> {
    let area = args[0].to_f64();
    let mean = args.get(1).map_or(0.0, Number::to_f64);
    let deviation = args.get(2).map_or(1.0, Number::to_f64);
    if !(0.0..1.0).contains(&area) || deviation <= 0.0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    approximate(study_calc_value::stats::normal_inv(area, mean, deviation))
}

/// `binomPdf(n, p, k)`: exact in its combinatorics, decimal in its probability.
fn binomial_probability(args: &[Number]) -> Result<Number, EvalError> {
    let successes = as_exact_integer(&args[0], "binomPdf")?
        .to_u64()
        .ok_or(EvalError::Math(MathError::Domain))?;
    let probability = args[1].to_f64();
    let trials = as_exact_integer(&args[2], "binomPdf")?
        .to_u64()
        .ok_or(EvalError::Math(MathError::Domain))?;
    if !(0.0..=1.0).contains(&probability) || successes > trials {
        return Err(EvalError::Math(MathError::Domain));
    }
    approximate(study_calc_value::stats::binomial_pdf(
        successes,
        trials,
        probability,
    ))
}

fn chi_square_probability(args: &[Number]) -> Result<Number, EvalError> {
    let x = args[0].to_f64();
    let freedom = args[1].to_f64();
    if freedom <= 0.0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    approximate(study_calc_value::stats::chi_square_cdf(x, freedom))
}

fn student_probability(args: &[Number]) -> Result<Number, EvalError> {
    let t = args[0].to_f64();
    let freedom = args[1].to_f64();
    if freedom <= 0.0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    approximate(study_calc_value::stats::student_t_cdf(t, freedom))
}

fn as_matrix<'a>(value: &'a Number, name: &str) -> Result<&'a study_calc_value::Matrix, EvalError> {
    match value {
        Number::Matrix(matrix) => Ok(matrix),
        _ => Err(EvalError::NotAMatrix(name.to_string())),
    }
}

fn determinant(value: &Number) -> Result<Number, EvalError> {
    as_matrix(value, "det")?
        .determinant()
        .map_err(EvalError::Math)
}

fn transpose(value: &Number) -> Result<Number, EvalError> {
    Ok(Number::Matrix(Box::new(
        as_matrix(value, "transpose")?.transpose(),
    )))
}

fn identity(value: &Number) -> Result<Number, EvalError> {
    let size = as_exact_integer(value, "identity")?
        .to_usize()
        .ok_or(EvalError::Math(MathError::Domain))?;
    if size == 0 || size > 64 {
        return Err(EvalError::Math(MathError::Domain));
    }
    Ok(Number::Matrix(Box::new(
        study_calc_value::Matrix::identity(size),
    )))
}

fn inverse(value: &Number) -> Result<Number, EvalError> {
    Ok(Number::Matrix(Box::new(
        as_matrix(value, "inv")?
            .inverse()
            .map_err(EvalError::Math)?,
    )))
}

fn row_reduced(value: &Number) -> Result<Number, EvalError> {
    Ok(Number::Matrix(Box::new(
        as_matrix(value, "rref")?.rref().map_err(EvalError::Math)?,
    )))
}

fn as_list<'a>(value: &'a Number, name: &str) -> Result<&'a [Number], EvalError> {
    match value {
        Number::List(items) => Ok(items),
        _ => Err(EvalError::NotAList(name.to_string())),
    }
}

fn conjugate(value: &Number) -> Result<Number, EvalError> {
    match value {
        Number::Complex(complex) => Ok(Number::Complex(Box::new(complex.conjugate()))),
        other => Ok(other.clone()),
    }
}

fn real_part(value: &Number) -> Result<Number, EvalError> {
    match value {
        Number::Complex(complex) => Ok(complex.re.clone()),
        other => Ok(other.clone()),
    }
}

fn imaginary_part(value: &Number) -> Result<Number, EvalError> {
    match value {
        Number::Complex(complex) => Ok(complex.im.clone()),
        _ => Ok(Number::integer(0)),
    }
}

fn argument(value: &Number, settings: &Settings) -> Result<Number, EvalError> {
    let radians = match value {
        Number::Complex(complex) => complex.argument(),
        other => other.to_f64().atan2(0.0),
    };
    let angle = match settings.angle {
        AngleUnit::Radian => radians,
        AngleUnit::Degree => radians.to_degrees(),
        AngleUnit::Gradian => radians.to_degrees() / 0.9,
    };
    approximate(angle)
}

fn magnitude(value: &Number) -> Result<Number, EvalError> {
    match value {
        Number::Complex(complex) => complex.modulus().map_err(EvalError::Math),
        other => Ok(other.abs()),
    }
}

fn dimension(value: &Number) -> Result<Number, EvalError> {
    if let Number::Matrix(matrix) = value {
        let (rows, columns) = matrix.shape();
        return Ok(Number::List(vec![
            Number::integer(rows as i64),
            Number::integer(columns as i64),
        ]));
    }
    Ok(Number::integer(as_list(value, "dim")?.len() as i64))
}

fn total(value: &Number) -> Result<Number, EvalError> {
    let mut sum = Number::integer(0);
    for item in as_list(value, "sum")? {
        sum = sum.add(item);
    }
    Ok(sum)
}

fn product_of(value: &Number) -> Result<Number, EvalError> {
    let mut product = Number::integer(1);
    for item in as_list(value, "product")? {
        product = product.mul(item);
    }
    Ok(product)
}

fn mean(value: &Number) -> Result<Number, EvalError> {
    let items = as_list(value, "mean")?;
    if items.is_empty() {
        return Err(EvalError::Math(MathError::Domain));
    }
    total(value)?
        .div(&Number::integer(items.len() as i64))
        .map_err(EvalError::Math)
}

fn median(value: &Number) -> Result<Number, EvalError> {
    let mut items: Vec<&Number> = as_list(value, "median")?.iter().collect();
    if items.is_empty() {
        return Err(EvalError::Math(MathError::Domain));
    }
    items.sort_by(|a, b| a.to_f64().total_cmp(&b.to_f64()));
    let middle = items.len() / 2;
    if items.len() % 2 == 1 {
        return Ok(items[middle].clone());
    }
    Ok(items[middle - 1]
        .add(items[middle])
        .div(&Number::integer(2))?)
}

/// The sample standard deviation, as the device's `stdev` reports it.
fn standard_deviation(value: &Number) -> Result<Number, EvalError> {
    let items = as_list(value, "stdev")?;
    if items.len() < 2 {
        return Err(EvalError::Math(MathError::Domain));
    }
    let average = mean(value)?.to_f64();
    let sum: f64 = items
        .iter()
        .map(|item| {
            let difference = item.to_f64() - average;
            difference * difference
        })
        .sum();
    approximate((sum / (items.len() - 1) as f64).sqrt())
}

fn extreme(args: &[Number], highest: bool) -> Result<Number, EvalError> {
    let mut best = args[0].clone();
    for argument in &args[1..] {
        let better = if highest {
            argument.to_f64() > best.to_f64()
        } else {
            argument.to_f64() < best.to_f64()
        };
        if better {
            best = argument.clone();
        }
    }
    Ok(best)
}

fn square_root(value: &Number, settings: &Settings) -> Result<Number, EvalError> {
    match value {
        Number::Approx(number) => {
            if *number < 0.0 {
                return negative_root(value, settings);
            }
            Ok(Number::approx(number.sqrt()))
        }
        Number::Symbolic(_) => Ok(Number::symbolic(Expr::square_root(value.to_expr()))),
        Number::Complex(_) => Ok(Number::symbolic(Expr::square_root(value.to_expr()))),
        Number::List(_) => Err(EvalError::ListNotSupported),
        // `sqrt(4_m^2)` is `2_m`; anything else keeps the unit inside a symbol.
        Number::Quantity(quantity) => Ok(Number::symbolic(Expr::square_root(
            quantity.value.to_expr(),
        ))),
        Number::Matrix(_) => Err(EvalError::Math(MathError::Domain)),
        Number::Exact(rational) => {
            if rational.is_negative() {
                return negative_root(value, settings);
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

/// `√-x`: an error in Real format (measured), `i·√x` in Rectangular.
fn negative_root(value: &Number, settings: &Settings) -> Result<Number, EvalError> {
    let magnitude = value.neg();
    match settings.complex {
        ComplexFormat::Real => Err(EvalError::NonReal),
        ComplexFormat::Rectangular | ComplexFormat::Polar => {
            let root = square_root(&magnitude, settings)?;
            Ok(Number::Complex(Box::new(study_calc_value::Complex::new(
                Number::integer(0),
                root,
            ))))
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
    fn the_library_answers_and_stays_exact_where_it_can() {
        let exact = Settings::default();
        assert_eq!(shown("factorial(5)", &exact), "120");
        assert_eq!(shown("factorial(0)", &exact), "1");
        assert_eq!(shown("gcd(12,18)", &exact), "6");
        assert_eq!(shown("lcm(4,6)", &exact), "12");
        assert_eq!(shown("mod(7,3)", &exact), "1");
        assert_eq!(shown("mod(-7,3)", &exact), "2");
        assert_eq!(shown("nCr(5,2)", &exact), "10");
        assert_eq!(shown("nPr(5,2)", &exact), "20");
        assert_eq!(shown("floor(7/2)", &exact), "3");
        assert_eq!(shown("ceil(7/2)", &exact), "4");
        assert_eq!(shown("round(5/2)", &exact), "3");
        assert_eq!(shown("sign(-3)", &exact), "-1");
        assert_eq!(shown("max(1,7,3)", &exact), "7");
        assert_eq!(shown("min(1,7,3)", &exact), "1");
    }

    #[test]
    fn transcendental_functions_answer_decimals() {
        let exact = Settings::default();
        assert_eq!(shown("log(100)", &exact), "2.");
        assert_eq!(shown("log(8,2)", &exact), "3.");
        assert_eq!(shown("exp(0)", &exact), "1.");
        assert_eq!(shown("sinh(0)", &exact), "0.");
        assert_eq!(shown("ln(2)", &exact), "0.69314718056");
        // `e` is a symbol in Auto mode, so `ln(e)` waits for the CAS to simplify.
        assert_eq!(shown("ln(e)", &exact), "ln(e)");
        let approximate = Settings::approximate();
        assert_eq!(shown("ln(e)", &approximate), "1.");
    }

    #[test]
    fn inverse_trigonometry_follows_the_angle_unit() {
        let radians = Settings::default();
        assert_eq!(shown("asin(1)", &radians), "1.57079632679");
        let degrees = Settings::degrees();
        assert_eq!(shown("asin(1)", &degrees), "90.");
        assert_eq!(shown("asin(0.5)", &degrees), "30.");
    }

    #[test]
    fn complex_answers_need_the_complex_format() {
        // Measured: Real format refuses a non-real answer.
        let real = Settings::default();
        assert_eq!(evaluate_str("sqrt(-1)", &real), Err(EvalError::NonReal));

        let rectangular = Settings {
            complex: ComplexFormat::Rectangular,
            ..Settings::default()
        };
        assert_eq!(shown("sqrt(-1)", &rectangular), "i");
        assert_eq!(shown("i^2", &rectangular), "-1");
        assert_eq!(shown("(3+4i)+(1-4i)", &rectangular), "4");
        assert_eq!(shown("conj(3+4i)", &rectangular), "3 - 4i");
        assert_eq!(shown("real(3+4i)", &rectangular), "3");
        assert_eq!(shown("imag(3+4i)", &rectangular), "4");
        assert_eq!(shown("abs(3+4i)", &rectangular), "5");
    }

    #[test]
    fn lists_sort_augment_and_fit() {
        let settings = Settings::default();
        assert_eq!(shown("sortA({3,1,2})", &settings), "{1, 2, 3}");
        assert_eq!(shown("augment({1,2},{3})", &settings), "{1, 2, 3}");
        // A perfect line: slope 2, intercept 1, r² = 1.
        assert_eq!(shown("LinReg({1,2,3},{3,5,7})", &settings), "{2., 1., 1.}");
        // y = x² through three points.
        assert_eq!(shown("QuadReg({0,1,2},{0,1,4})", &settings), "{1., 0., 0.}");
        // y = 3·2^x.
        assert_eq!(shown("ExpReg({0,1,2},{3,6,12})", &settings), "{3., 2.}");
        assert!(matches!(
            evaluate_str("LinReg({1,1},{1,2})", &settings),
            Err(EvalError::Math(MathError::Domain))
        ));
    }

    #[test]
    fn distributions_answer_decimals() {
        let settings = Settings::default();
        assert_eq!(shown("normPdf(0)", &settings), "0.398942280401");
        assert_eq!(shown("normCdf(0)", &settings), "0.5");
        assert_eq!(shown("normCdf(1.96)", &settings), "0.975002104852");
        assert_eq!(shown("binomPdf(3,0.5,5)", &settings), "0.3125");
        assert_eq!(shown("chi2Cdf(7.815,3)", &settings), "0.950006097025");
        assert_eq!(shown("tcdf(2.228,10)", &settings), "0.974994114091");
        assert!(matches!(
            evaluate_str("normCdf(0,1,0,0)", &settings),
            Err(EvalError::Math(MathError::Domain))
        ));
    }

    #[test]
    fn matrices_answer_determinants_and_elimination() {
        let settings = Settings::default();
        assert_eq!(shown("[1,2;3,4]", &settings), "[1, 2; 3, 4]");
        // Exact while every entry is exact.
        assert_eq!(shown("det([1,2;3,4])", &settings), "-2");
        assert_eq!(shown("det([2,0;0,3])", &settings), "6");
        assert_eq!(shown("transpose([1,2;3,4])", &settings), "[1, 3; 2, 4]");
        assert_eq!(shown("dim([1,2,3;4,5,6])", &settings), "{2, 3}");
        assert_eq!(shown("identity(2)", &settings), "[1, 0; 0, 1]");
        // Elimination goes through floats, as the device's display shows.
        assert_eq!(shown("rref([1,2;3,4])", &settings), "[1., 0.; 0., 1.]");
        assert_eq!(shown("inv([1,2;3,4])", &settings), "[-2., 1.; 1.5, -0.5]");
        assert_eq!(shown("det([1,2;2,4])", &settings), "0");
        assert!(matches!(
            evaluate_str("det(3)", &settings),
            Err(EvalError::NotAMatrix(_))
        ));
        assert!(matches!(
            evaluate_str("inv([1,2;2,4])", &settings),
            Err(EvalError::Math(MathError::Domain))
        ));
    }

    #[test]
    fn units_convert_by_dimension() {
        let settings = Settings::default();
        // A unit is a value; arithmetic combines and converts it.
        assert_eq!(shown("10_m", &settings), "10_m");
        assert_eq!(shown("10_m + 5_m", &settings), "15_m");
        // The answer is in the left operand's unit, as the device converts.
        assert_eq!(shown("10_ft + 1_m", &settings), "13.280839895_ft");
        assert_eq!(shown("1_m + 10_ft", &settings), "4.048_m");
        assert_eq!(shown("10_m - 2_m", &settings), "8_m");
        assert_eq!(shown("2_m * 3_s", &settings), "6_m*s");
        // Implied multiplication binds with `/` left to right, as measured, so a
        // compound divisor needs its parentheses.
        assert_eq!(shown("10_m / (2_s)", &settings), "5_m*s^-1");
        assert_eq!(shown("1_h", &settings), "1_h");
        // An hour is 60 minutes exactly, but the conversion goes through a float.
        assert_eq!(shown("60_min + 1_h", &settings), "120._min");
        // Unlike dimensions are refused rather than silently added.
        assert!(evaluate_str("1_m + 1_s", &settings).is_err());
        assert!(matches!(
            evaluate_str("1_banana", &settings),
            Err(EvalError::UnknownUnit(_))
        ));
    }

    #[test]
    fn lists_aggregate_exactly_where_they_can() {
        let settings = Settings::default();
        assert_eq!(shown("{1,2,3}", &settings), "{1, 2, 3}");
        assert_eq!(shown("sum({1,2,3})", &settings), "6");
        assert_eq!(shown("product({2,3,4})", &settings), "24");
        assert_eq!(shown("dim({1,2,3})", &settings), "3");
        assert_eq!(shown("mean({1,2,3,4})", &settings), "5/2");
        assert_eq!(shown("median({1,2,9})", &settings), "2");
        assert_eq!(shown("median({1,2,3,4})", &settings), "5/2");
        assert_eq!(shown("{1,2}+{3,4}", &settings), "{4, 6}");
        assert_eq!(shown("stdev({1,2,3,4})", &settings), "1.29099444874");
        assert!(matches!(
            evaluate_str("sum(3)", &settings),
            Err(EvalError::NotAList(_))
        ));
    }

    #[test]
    fn impossible_arguments_are_refused() {
        let settings = Settings::default();
        assert_eq!(
            evaluate_str("ln(0)", &settings),
            Err(EvalError::Math(MathError::Domain))
        );
        assert_eq!(
            evaluate_str("asin(2)", &settings),
            Err(EvalError::Math(MathError::Domain))
        );
        assert_eq!(
            evaluate_str("factorial(1.5)", &settings),
            Err(EvalError::NotAWholeNumber("factorial".into()))
        );
        assert!(matches!(
            evaluate_str("nope(1)", &settings),
            Err(EvalError::UnknownFunction(_))
        ));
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
