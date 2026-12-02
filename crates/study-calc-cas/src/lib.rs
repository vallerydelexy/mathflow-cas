//! The symbolic boundary.
//!
//! The calculator app asks for a *command* and gets an [`Answer`] back. Which
//! commands a backend supports is part of the trait, because a platform without
//! a CAS (a phone with no `giac.exe`, or the non-CAS CX II) must be able to say
//! so instead of failing at the menu.
//!
//! ```
//! use study_calc_cas::{Answer, Cas, CasError, Command, Request};
//!
//! struct Nothing;
//!
//! impl Cas for Nothing {
//!     fn supports(&self, _command: Command) -> bool {
//!         false
//!     }
//!     fn run(&mut self, _request: Request<'_>) -> Result<Answer, CasError> {
//!         Err(CasError::Unsupported)
//!     }
//! }
//!
//! assert!(!Nothing.supports(Command::Factor));
//! ```

#![deny(missing_docs)]

use std::fmt;

use study_calc_value::{Expr, Number};

/// What the calculator can ask a CAS to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Command {
    /// `simplify(expr)`
    Simplify,
    /// `expand(expr)`
    Expand,
    /// `factor(expr)`
    Factor,
    /// `solve(equation, variable)`
    Solve,
    /// `diff(expr, variable)`
    Diff,
    /// `integrate(expr, variable[, low, high])`
    Integrate,
    /// `Σ(expr, variable, low, high)`, the device's sum sign.
    Sum,
    /// `∏(expr, variable, low, high)`, the device's product sign.
    Product,
    /// `lim(expr, variable, point)`
    Limit,
    /// `seq(expr, variable, low, high)`
    Seq,
    /// `eigenvals(matrix)`
    Eigenvals,
    /// A decimal approximation, to the document's digits.
    Approx,
}

impl Command {
    /// Every command, in menu order.
    pub const ALL: [Command; 12] = [
        Command::Simplify,
        Command::Expand,
        Command::Factor,
        Command::Solve,
        Command::Diff,
        Command::Integrate,
        Command::Sum,
        Command::Product,
        Command::Limit,
        Command::Seq,
        Command::Eigenvals,
        Command::Approx,
    ];

    /// The name the device's menus use.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Command::Simplify => "simplify",
            Command::Expand => "expand",
            Command::Factor => "factor",
            Command::Solve => "solve",
            Command::Diff => "diff",
            Command::Integrate => "integrate",
            Command::Sum => "sum",
            Command::Product => "product",
            Command::Limit => "lim",
            Command::Seq => "seq",
            Command::Eigenvals => "eigenvals",
            Command::Approx => "approx",
        }
    }

    /// Whether this command needs a variable named (`solve`, `diff`, …).
    #[must_use]
    pub fn takes_variable(self) -> bool {
        matches!(
            self,
            Command::Solve
                | Command::Diff
                | Command::Integrate
                | Command::Sum
                | Command::Product
                | Command::Limit
                | Command::Seq
        )
    }
}

/// One request to the backend.
#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    /// What to compute.
    pub command: Command,
    /// The expression, as the device would type it.
    pub input: &'a str,
    /// The variable, for the commands that take one.
    pub variable: Option<&'a str>,
    /// The bounds of a definite integral, a sum or a sequence.
    pub bounds: Option<(&'a str, &'a str)>,
    /// The point a limit approaches.
    pub point: Option<&'a str>,
}

/// What the backend answered.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    /// A value the calculator can show directly.
    Value(Number),
    /// An exact answer the device keeps symbolic.
    Symbolic(Expr),
}

/// Why a command did not produce an answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CasError {
    /// This backend does not offer the command (no CAS on this platform).
    Unsupported,
    /// The backend is not installed or cannot be started.
    Unavailable(String),
    /// The backend took too long and was stopped.
    Timeout,
    /// The backend failed or refused the input.
    Failed(String),
    /// The backend answered in a form we cannot represent yet.
    Unparsed(String),
}

impl fmt::Display for CasError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CasError::Unsupported => f.write_str("this build has no algebra system"),
            CasError::Unavailable(why) => write!(f, "no algebra system: {why}"),
            CasError::Timeout => f.write_str("the algebra system timed out"),
            CasError::Failed(why) => write!(f, "the algebra system failed: {why}"),
            CasError::Unparsed(reply) => {
                write!(f, "cannot represent this answer yet: {reply}")
            }
        }
    }
}

impl std::error::Error for CasError {}

/// A symbolic backend.
pub trait Cas {
    /// Whether this backend offers `command`.
    fn supports(&self, command: Command) -> bool;

    /// Runs one command.
    fn run(&mut self, request: Request<'_>) -> Result<Answer, CasError>;
}
