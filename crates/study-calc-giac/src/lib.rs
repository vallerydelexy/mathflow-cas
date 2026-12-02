//! Giac as the algebra backend.
//!
//! One `giac.exe` call per command: measured at ~0.25 s, which is below what the
//! device itself takes, and graph sampling never comes here. A persistent child
//! is not an option — its readline console reads one line from a pipe and then
//! blocks (measured), and `-io` needs xcas's private handshake.
//!
//! The reply is Giac's own text (`list[-2,2]`, `sqrt(2)`). It is parsed into our
//! AST and printed by `study-calc-value`; Giac's text never reaches the screen.

#![deny(missing_docs)]

use std::fmt;
use std::path::PathBuf;
use std::process::{Command as Process, Stdio};
use std::time::{Duration, Instant};

use num_bigint::BigInt;
use num_rational::BigRational;
use study_calc_cas::{Answer, Cas, CasError, Command, Request};
use study_calc_value::{Expr, Number};

/// How long one command may take before the child is killed.
const TIMEOUT: Duration = Duration::from_secs(15);

/// The default install location on Windows (the Xcas installer puts it here).
const DEFAULT_WINDOWS_PATH: &str = r"C:\xcas\giac.exe";

/// Giac behind the [`Cas`] trait.
pub struct Giac {
    program: PathBuf,
}

impl fmt::Debug for Giac {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Giac")
            .field("program", &self.program)
            .finish()
    }
}

impl Giac {
    /// Finds the algebra system: `STUDY_CALC_GIAC`, then the Xcas install path,
    /// then `giac` on `PATH`.
    pub fn discover() -> Result<Self, CasError> {
        if let Ok(explicit) = std::env::var("STUDY_CALC_GIAC") {
            let path = PathBuf::from(explicit);
            if path.is_file() {
                return Ok(Giac { program: path });
            }
            return Err(CasError::Unavailable(format!(
                "STUDY_CALC_GIAC points at {}, which is not a file",
                path.display()
            )));
        }
        let default = PathBuf::from(DEFAULT_WINDOWS_PATH);
        if default.is_file() {
            return Ok(Giac { program: default });
        }
        Ok(Giac {
            program: PathBuf::from("giac"),
        })
    }

    /// Uses a specific executable.
    #[must_use]
    pub fn at(program: impl Into<PathBuf>) -> Self {
        Giac {
            program: program.into(),
        }
    }

    /// Runs one Giac expression and returns its last line of output.
    fn evaluate(&self, expression: &str) -> Result<String, CasError> {
        let mut child = Process::new(&self.program)
            .arg(expression)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| {
                CasError::Unavailable(format!("{}: {error}", self.program.display()))
            })?;

        let started = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    let output = child
                        .wait_with_output()
                        .map_err(|error| CasError::Failed(error.to_string()))?;
                    if !status.success() {
                        let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
                        return Err(CasError::Failed(if message.is_empty() {
                            format!("exit {status}")
                        } else {
                            message
                        }));
                    }
                    let text = String::from_utf8_lossy(&output.stdout).to_string();
                    return answer_line(&text);
                }
                Ok(None) if started.elapsed() > TIMEOUT => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(CasError::Timeout);
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(10)),
                Err(error) => return Err(CasError::Failed(error.to_string())),
            }
        }
    }
}

impl Cas for Giac {
    fn supports(&self, _command: Command) -> bool {
        true
    }

    fn run(&mut self, request: Request<'_>) -> Result<Answer, CasError> {
        if request.command.takes_variable() && request.variable.is_none() {
            return Err(CasError::Failed(format!(
                "{} needs a variable",
                request.command.name()
            )));
        }
        let expression = command_expression(request);
        let reply = self.evaluate(&expression)?;
        parse_reply(&reply)
    }
}

/// The Giac call for a request.
fn command_expression(request: Request<'_>) -> String {
    let input = request.input;
    match request.command {
        Command::Simplify => format!("simplify({input})"),
        Command::Expand => format!("expand({input})"),
        Command::Factor => format!("factor({input})"),
        Command::Approx => format!("approx({input}, 12)"),
        Command::Solve => format!("solve({input}, {})", request.variable.unwrap_or("x")),
        Command::Diff => format!("diff({input}, {})", request.variable.unwrap_or("x")),
        Command::Integrate => format!("integrate({input}, {})", request.variable.unwrap_or("x")),
    }
}

/// The answer in a Giac transcript: banner and timing lines are noise, the last
/// line that is not one of them is the result.
fn answer_line(transcript: &str) -> Result<String, CasError> {
    let answer = transcript
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty() && !is_noise(line))
        .unwrap_or_default()
        .to_string();
    if answer.is_empty() {
        return Err(CasError::Failed("empty answer".into()));
    }
    Ok(answer)
}

/// Banner, welcome and timing lines: Giac's own chatter, never an answer.
fn is_noise(line: &str) -> bool {
    ["//", "Added ", "Welcome", "***", "Press CTRL", "Type ?"]
        .iter()
        .any(|prefix| line.starts_with(prefix))
}

/// Giac's text as one of our values. Anything we cannot represent yet is an
/// honest `Unparsed`, never a string on the screen.
fn parse_reply(reply: &str) -> Result<Answer, CasError> {
    let text = reply.trim();
    if let Some(number) = parse_number(text) {
        return Ok(Answer::Value(number));
    }
    if text == "pi" {
        return Ok(Answer::Symbolic(Expr::pi()));
    }
    if let Some(inner) = text.strip_prefix("sqrt(").and_then(|r| r.strip_suffix(')')) {
        if let Some(radicand) = parse_number(inner) {
            return Ok(Answer::Symbolic(Expr::square_root(radicand.to_expr())));
        }
    }
    // `-sqrt(2)` and friends: a leading minus on a recognised symbol.
    if let Some(rest) = text.strip_prefix('-') {
        if let Ok(Answer::Symbolic(expression)) = parse_reply(rest) {
            return Ok(Answer::Symbolic(study_calc_value::Expr::Neg(Box::new(
                expression,
            ))));
        }
    }
    Err(CasError::Unparsed(reply.to_string()))
}

/// An integer, a fraction `a/b`, or a decimal.
fn parse_number(text: &str) -> Option<Number> {
    let text = text.trim();
    let (negative, body) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let value = if let Some((numerator, denominator)) = body.split_once('/') {
        let numerator = numerator.parse::<BigInt>().ok()?;
        let denominator = denominator.parse::<BigInt>().ok()?;
        if denominator == BigInt::from(0) {
            return None;
        }
        Number::rational(BigRational::new(numerator, denominator))
    } else if body.chars().all(|c| c.is_ascii_digit()) && !body.is_empty() {
        Number::rational(BigRational::from_integer(body.parse::<BigInt>().ok()?))
    } else if body.contains('.') {
        Number::approx(body.parse::<f64>().ok()?)
    } else {
        return None;
    };
    Some(if negative { value.neg() } else { value })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn giac() -> Option<Giac> {
        let system = Giac::discover().ok()?;
        // A missing binary is not a test failure: it is a machine without Xcas.
        system.evaluate("1+1").ok().map(|_| system)
    }

    #[test]
    fn a_pipe_of_numbers_and_fractions_reads_back() {
        assert_eq!(parse_number("42").unwrap(), Number::integer(42));
        assert_eq!(parse_number("-7").unwrap(), Number::integer(-7));
        assert_eq!(parse_number("1/2").unwrap(), Number::exact(1, 2));
        assert_eq!(parse_number("1.5").unwrap(), Number::approx(1.5));
        assert!(parse_number("x+1").is_none());
    }

    #[test]
    fn banner_lines_are_not_the_answer() {
        let transcript = "// Maximum number of parallel threads 8\n\
                          Added 0 synonyms\n\
                          1/2\n\
                          // Time 0.01\n";
        assert_eq!(answer_line(transcript).unwrap(), "1/2");
    }

    #[test]
    fn replies_we_cannot_hold_are_reported_not_printed() {
        assert_eq!(
            parse_reply("(x-1)*(x+1)"),
            Err(CasError::Unparsed("(x-1)*(x+1)".to_string()))
        );
        assert_eq!(
            parse_reply("sqrt(2)"),
            Ok(Answer::Symbolic(Expr::square_root(Expr::integer(2))))
        );
    }

    #[test]
    fn simplify_adds_fractions_exactly() {
        let Some(mut system) = giac() else {
            eprintln!("no giac on this machine; skipping");
            return;
        };
        let answer = system.run(Request {
            command: Command::Simplify,
            input: "1/3+1/6",
            variable: None,
        });
        assert_eq!(answer, Ok(Answer::Value(Number::exact(1, 2))));
    }

    #[test]
    fn approx_turns_pi_into_the_devices_digits() {
        let Some(mut system) = giac() else {
            eprintln!("no giac on this machine; skipping");
            return;
        };
        let answer = system
            .run(Request {
                command: Command::Approx,
                input: "pi",
                variable: None,
            })
            .expect("approx answers");
        let Answer::Value(number) = answer else {
            panic!("approx should answer with a value, got {answer:?}");
        };
        // Twelve significant digits, as the device's Float shows them.
        assert_eq!(
            study_calc_value::format(&number, &study_calc_value::Settings::default()),
            "3.14159265359"
        );
    }

    #[test]
    fn a_command_without_its_variable_is_refused() {
        let mut system = Giac::at(DEFAULT_WINDOWS_PATH);
        let answer = system.run(Request {
            command: Command::Diff,
            input: "x^2",
            variable: None,
        });
        assert!(matches!(answer, Err(CasError::Failed(_))));
    }
}
