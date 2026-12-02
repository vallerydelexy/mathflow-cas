//! The entry grammar: what the device accepts when you type, and in what order
//! it binds.
//!
//! Two rules are the device's and not mathematics': `^` binds tighter than a
//! leading minus (`-2^2` is `-4`) and it is right-associative (`2^3^2` is
//! `512`); a product may be written by putting the factors side by side
//! (`2(3+4)` is `14`).
//!
//! ```
//! use study_calc_parse::parse;
//!
//! let expression = parse("2(3+4)").expect("parses");
//! assert_eq!(expression.to_string(), "2 * (3 + 4)");
//! ```

#![deny(missing_docs)]

use std::fmt;

use num_bigint::BigInt;
use num_rational::BigRational;
use study_calc_value::Number;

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
    fn symbol(self) -> char {
        match self {
            BinOp::Add => '+',
            BinOp::Sub => '-',
            BinOp::Mul => '*',
            BinOp::Div => '/',
            BinOp::Pow => '^',
        }
    }
}

/// A number as it was typed. A decimal literal is *not* a fraction: the device
/// keeps `1.5` as a decimal in Auto mode and only reads it exactly in Exact mode.
#[derive(Clone, Debug, PartialEq)]
pub enum Literal {
    /// Digits with no point: exact in every mode.
    Integer(BigInt),
    /// A decimal literal, kept as typed (`1.5`, `1.5e-2`).
    Decimal(String),
}

impl Literal {
    /// The value this literal has in Exact (`exact`) or Auto/Approximate mode.
    #[must_use]
    pub fn as_number(&self, exact: bool) -> Number {
        match self {
            Literal::Integer(digits) => Number::rational(BigRational::from_integer(digits.clone())),
            Literal::Decimal(text) if exact => Number::rational(decimal_to_rational(text)),
            Literal::Decimal(text) => Number::approx(text.parse::<f64>().unwrap_or(f64::NAN)),
        }
    }
}

impl fmt::Display for Literal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Literal::Integer(digits) => f.write_str(&digits.to_string()),
            Literal::Decimal(text) => f.write_str(text),
        }
    }
}

/// An expression as typed.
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
    /// A bare name: a constant, or a variable once the store exists.
    Name(String),
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_expr(self, f, 0)
    }
}

/// Printing precedence, so an expression prints back the way it parses:
/// `2 * (3 + 4)`, never `2 * 3 + 4`.
fn precedence(op: BinOp) -> u8 {
    match op {
        BinOp::Add | BinOp::Sub => 1,
        BinOp::Mul | BinOp::Div => 2,
        BinOp::Pow => 3,
    }
}

fn write_expr(expression: &Expr, f: &mut fmt::Formatter<'_>, minimum: u8) -> fmt::Result {
    let level = match expression {
        Expr::Bin(op, ..) => precedence(*op),
        Expr::Neg(_) => 3,
        Expr::Literal(_) => 0,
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
    }

    if parenthesised {
        f.write_str(")")?;
    }
    Ok(())
}

/// Why the input could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    /// A character that cannot start a token.
    UnexpectedChar(char),
    /// The input ended while something was still open.
    UnexpectedEnd,
    /// A token in a place the grammar does not allow.
    UnexpectedToken(String),
    /// Anything else, with the device's way of saying it.
    Message(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::UnexpectedChar(c) => write!(f, "syntax error: unexpected '{c}'"),
            ParseError::UnexpectedEnd => f.write_str("syntax error: unexpected end of input"),
            ParseError::UnexpectedToken(token) => write!(f, "syntax error: unexpected '{token}'"),
            ParseError::Message(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for ParseError {}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Number(String),
    Name(String),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    LeftParen,
    RightParen,
    Comma,
    End,
}

impl Token {
    fn describe(&self) -> String {
        match self {
            Token::Number(text) => text.clone(),
            Token::Name(name) => name.clone(),
            Token::Plus => "+".into(),
            Token::Minus => "-".into(),
            Token::Star => "*".into(),
            Token::Slash => "/".into(),
            Token::Caret => "^".into(),
            Token::LeftParen => "(".into(),
            Token::RightParen => ")".into(),
            Token::Comma => ",".into(),
            Token::End => "end of input".into(),
        }
    }

    /// Whether this token can begin a factor, which is what makes a product
    /// implicit: `2(3+4)`, `2x`, `(1+2)(3+4)`.
    ///
    /// A literal cannot: `2 3` and `(1+2)3` are refused, as the device refuses
    /// them. Lists are the exception, and they carry their own separator.
    fn starts_factor(&self) -> bool {
        matches!(self, Token::Name(_) | Token::LeftParen)
    }
}

fn lex(input: &str) -> Result<Vec<Token>, ParseError> {
    let chars: Vec<char> = input.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let c = chars[index];
        match c {
            c if c.is_whitespace() => index += 1,
            '+' => {
                tokens.push(Token::Plus);
                index += 1;
            }
            '-' => {
                tokens.push(Token::Minus);
                index += 1;
            }
            '*' => {
                tokens.push(Token::Star);
                index += 1;
            }
            '/' => {
                tokens.push(Token::Slash);
                index += 1;
            }
            '^' => {
                tokens.push(Token::Caret);
                index += 1;
            }
            '(' => {
                tokens.push(Token::LeftParen);
                index += 1;
            }
            ')' => {
                tokens.push(Token::RightParen);
                index += 1;
            }
            ',' => {
                tokens.push(Token::Comma);
                index += 1;
            }
            c if c.is_ascii_digit() || c == '.' => {
                let start = index;
                while index < chars.len() && (chars[index].is_ascii_digit() || chars[index] == '.')
                {
                    index += 1;
                }
                // An exponent belongs to the literal: 1.5E-3.
                if index < chars.len() && (chars[index] == 'e' || chars[index] == 'E') {
                    let mut lookahead = index + 1;
                    if lookahead < chars.len()
                        && (chars[lookahead] == '+' || chars[lookahead] == '-')
                    {
                        lookahead += 1;
                    }
                    if lookahead < chars.len() && chars[lookahead].is_ascii_digit() {
                        index = lookahead;
                        while index < chars.len() && chars[index].is_ascii_digit() {
                            index += 1;
                        }
                    }
                }
                tokens.push(Token::Number(chars[start..index].iter().collect()));
            }
            c if c.is_alphabetic() || c == '_' => {
                let start = index;
                while index < chars.len() && (chars[index].is_alphanumeric() || chars[index] == '_')
                {
                    index += 1;
                }
                tokens.push(Token::Name(chars[start..index].iter().collect()));
            }
            other => return Err(ParseError::UnexpectedChar(other)),
        }
    }
    tokens.push(Token::End);
    Ok(tokens)
}

/// The largest exponent a typed literal may carry, so `1e999999999` is refused
/// rather than built.
const MAX_LITERAL_EXPONENT: i32 = 1_000;
/// The most digits a typed literal may hold.
const MAX_LITERAL_DIGITS: usize = 1_000;

/// Reads a decimal literal into the exact value it names: `1.5` is `3/2`,
/// `2E3` is `2000`, both exactly.
fn literal(text: &str) -> Result<Literal, ParseError> {
    let (mantissa, exponent) = match text.find(['e', 'E']) {
        Some(position) => {
            let digits = &text[position + 1..];
            let exponent = digits.parse::<i64>().map_err(|_| {
                ParseError::Message(format!("syntax error: '{text}' is not a number"))
            })?;
            (&text[..position], exponent)
        }
        None => (text, 0),
    };
    // A literal is entry, not computation: refuse what no screen would show.
    if exponent.abs() > i64::from(MAX_LITERAL_EXPONENT) || mantissa.len() > MAX_LITERAL_DIGITS {
        return Err(ParseError::Message("overflow: number too large".into()));
    }
    let exponent = exponent as i32;
    let (whole, fraction) = match mantissa.split_once('.') {
        Some((whole, fraction)) => (whole, fraction),
        None => (mantissa, ""),
    };
    if whole.is_empty() && fraction.is_empty() {
        return Err(ParseError::Message(format!(
            "syntax error: '{text}' is not a number"
        )));
    }
    if !digits_only(whole) || !digits_only(fraction) || (whole.is_empty() && fraction.is_empty()) {
        return Err(ParseError::Message(format!(
            "syntax error: '{text}' is not a number"
        )));
    }
    if exponent == 0 && fraction.is_empty() {
        let digits = whole
            .parse::<BigInt>()
            .map_err(|_| ParseError::Message(format!("syntax error: '{text}' is not a number")))?;
        return Ok(Literal::Integer(digits));
    }
    Ok(Literal::Decimal(text.to_string()))
}

/// Empty is allowed (`.5` has no whole part); anything else must be digits.
fn digits_only(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_digit())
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

/// The deepest nesting a typed line may reach. The device refuses far less, and
/// an uncapped recursion overflows the stack, which no error handler can catch.
const MAX_DEPTH: u32 = 200;

struct Parser {
    tokens: Vec<Token>,
    index: usize,
    depth: u32,
}

impl Parser {
    fn peek(&self) -> &Token {
        &self.tokens[self.index]
    }

    fn advance(&mut self) -> Token {
        let token = self.tokens[self.index].clone();
        if self.index + 1 < self.tokens.len() {
            self.index += 1;
        }
        token
    }

    fn expect(&mut self, token: Token) -> Result<(), ParseError> {
        if *self.peek() == token {
            self.advance();
            Ok(())
        } else {
            Err(ParseError::UnexpectedToken(self.peek().describe()))
        }
    }

    fn parse_sum(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_product()?;
        loop {
            let op = match self.peek() {
                Token::Plus => BinOp::Add,
                Token::Minus => BinOp::Sub,
                _ => return Ok(left),
            };
            self.advance();
            let right = self.parse_product()?;
            left = Expr::Bin(op, Box::new(left), Box::new(right));
        }
    }

    fn parse_product(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                Token::Star => Some(BinOp::Mul),
                Token::Slash => Some(BinOp::Div),
                token if token.starts_factor() => Some(BinOp::Mul),
                _ => None,
            };
            let Some(op) = op else { return Ok(left) };
            if op != BinOp::Mul || !self.peek().starts_factor() {
                self.advance();
            }
            let right = self.parse_unary()?;
            left = Expr::Bin(op, Box::new(left), Box::new(right));
        }
    }

    /// A minus in front of a power binds looser than the power: `-2^2` is
    /// `-(2^2)`.
    fn parse_unary(&mut self) -> Result<Expr, ParseError> {
        if *self.peek() == Token::Minus {
            self.advance();
            self.enter()?;
            let inner = self.parse_unary();
            self.depth -= 1;
            return Ok(Expr::Neg(Box::new(inner?)));
        }
        if *self.peek() == Token::Plus {
            self.advance();
            return self.parse_unary();
        }
        self.parse_power()
    }

    fn parse_power(&mut self) -> Result<Expr, ParseError> {
        let base = self.parse_primary()?;
        if *self.peek() == Token::Caret {
            self.advance();
            // Right-associative, and the exponent may be signed: 2^-3.
            let exponent = self.parse_unary()?;
            return Ok(Expr::Bin(BinOp::Pow, Box::new(base), Box::new(exponent)));
        }
        Ok(base)
    }

    fn enter(&mut self) -> Result<(), ParseError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(ParseError::Message(
                "expression is nested too deeply".into(),
            ));
        }
        Ok(())
    }

    fn parse_primary(&mut self) -> Result<Expr, ParseError> {
        self.enter()?;
        let parsed = self.parse_primary_inner();
        self.depth -= 1;
        parsed
    }

    fn parse_primary_inner(&mut self) -> Result<Expr, ParseError> {
        match self.advance() {
            Token::Number(text) => Ok(Expr::Literal(literal(&text)?)),
            Token::Name(name) => {
                if *self.peek() == Token::LeftParen {
                    self.advance();
                    let mut args = Vec::new();
                    if *self.peek() != Token::RightParen {
                        loop {
                            args.push(self.parse_sum()?);
                            if *self.peek() == Token::Comma {
                                self.advance();
                            } else {
                                break;
                            }
                        }
                    }
                    self.expect(Token::RightParen)?;
                    Ok(Expr::Call(name, args))
                } else {
                    Ok(Expr::Name(name))
                }
            }
            Token::LeftParen => {
                let inner = self.parse_sum()?;
                self.expect(Token::RightParen)?;
                Ok(inner)
            }
            token => Err(ParseError::UnexpectedToken(token.describe())),
        }
    }
}

/// Reads `input` as the device would.
pub fn parse(input: &str) -> Result<Expr, ParseError> {
    let tokens = lex(input)?;
    let mut parser = Parser {
        tokens,
        index: 0,
        depth: 0,
    };
    let expression = parser.parse_sum()?;
    match parser.peek() {
        Token::End => Ok(expression),
        token => Err(ParseError::UnexpectedToken(token.describe())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(input: &str) -> String {
        parse(input).expect("parses").to_string()
    }

    #[test]
    fn multiplication_and_division_are_left_associative() {
        assert_eq!(render("1+2*3"), "1 + 2 * 3");
        assert_eq!(render("8/4/2"), "8 / 4 / 2");
        assert_eq!(render("1-2-3"), "1 - 2 - 3");
    }

    #[test]
    fn power_binds_tighter_than_minus() {
        let expression = parse("-2^2").expect("parses");
        assert_eq!(expression.to_string(), "-2 ^ 2");
        assert_eq!(render("2^3^2"), "2 ^ 3 ^ 2");
    }

    #[test]
    fn juxtaposition_is_multiplication() {
        assert_eq!(render("2(3+4)"), "2 * (3 + 4)");
        assert_eq!(render("(1+2)(3+4)"), "(1 + 2) * (3 + 4)");
        assert_eq!(render("2x"), "2 * x");
    }

    #[test]
    fn decimal_literals_are_kept_as_typed() {
        let expression = parse("1.5").expect("parses");
        assert_eq!(expression.to_string(), "1.5");
        assert!(matches!(expression, Expr::Literal(Literal::Decimal(_))));
        // And become exact or approximate according to the document's mode.
        let Expr::Literal(literal) = &expression else {
            panic!("literal");
        };
        assert_eq!(
            study_calc_value::format(&literal.as_number(true), &Default::default()),
            "3/2"
        );
        assert_eq!(
            study_calc_value::format(&literal.as_number(false), &Default::default()),
            "1.5"
        );
    }

    #[test]
    fn juxtaposed_literals_are_refused() {
        assert!(parse("2 3").is_err());
        assert!(parse("(1+2)3").is_err());
        // While the forms the device accepts still work.
        assert!(parse("2(3+4)").is_ok());
        assert!(parse("2x").is_ok());
        assert!(parse("2sin(3)").is_ok());
    }

    #[test]
    fn absurd_exponents_are_refused_not_swallowed() {
        assert!(parse("1e9999999999").is_err());
        assert!(parse("1E-2147483648").is_err());
        assert!(parse("1E2147483647").is_err());
        assert!(parse("1.5e-2").is_ok());
    }

    #[test]
    fn deep_nesting_is_refused_not_overflowed() {
        let deep = format!("{}1{}", "(".repeat(500), ")".repeat(500));
        assert!(parse(&deep).is_err());
    }

    #[test]
    fn scientific_notation_is_a_literal() {
        assert_eq!(render("2E3"), "2E3");
        assert_eq!(render("1.5e-2"), "1.5e-2");
        let expression = parse("1.5e-2").expect("parses");
        let Expr::Literal(literal) = &expression else {
            panic!("literal");
        };
        assert_eq!(
            study_calc_value::format(&literal.as_number(true), &Default::default()),
            "3/200"
        );
    }

    #[test]
    fn calls_take_arguments() {
        assert_eq!(render("sin(30)"), "sin(30)");
        assert_eq!(render("max(1, 2)"), "max(1, 2)");
    }

    #[test]
    fn unbalanced_parentheses_are_errors() {
        assert!(parse("(1+2").is_err());
        assert!(parse("1+").is_err());
        assert!(parse("*3").is_err());
    }
}
