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

use study_calc_cas::{Answer, Cas, CasError, Command, Request};
use study_calc_eval::evaluate;
use study_calc_parse::parse;
use study_calc_value::{Number, Settings};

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
    // Giac writes a matrix as nested lists; ours is rows separated by `;`.
    let input = &giac_matrix(request.input).unwrap_or_else(|| request.input.to_string());
    match request.command {
        Command::Simplify => format!("simplify({input})"),
        Command::Expand => format!("expand({input})"),
        Command::Factor => format!("factor({input})"),
        Command::Approx => format!("approx({input}, 12)"),
        Command::Solve => format!("solve({input}, {})", request.variable.unwrap_or("x")),
        Command::Diff => format!("diff({input}, {})", request.variable.unwrap_or("x")),
        Command::Integrate => match request.bounds {
            Some((low, high)) => format!(
                "integrate({input}, {0}, {low}, {high})",
                request.variable.unwrap_or("x")
            ),
            None => format!("integrate({input}, {})", request.variable.unwrap_or("x")),
        },
        Command::Product => match request.bounds {
            Some((low, high)) => format!(
                "product({input}, {0}={low}..{high})",
                request.variable.unwrap_or("k")
            ),
            None => format!("product({input}, {})", request.variable.unwrap_or("k")),
        },
        Command::Seq => match request.bounds {
            Some((low, high)) => format!(
                "seq({input}, {0}={low}..{high})",
                request.variable.unwrap_or("k")
            ),
            None => format!("seq({input}, {})", request.variable.unwrap_or("k")),
        },
        Command::Limit => format!(
            "limit({input}, {}, {})",
            request.variable.unwrap_or("x"),
            request.point.unwrap_or("0")
        ),
        Command::Eigenvals => format!("eigenvals({input})"),
        // Giac writes a range with `=`, which is why this is not `sum(f, k)`.
        Command::Sum => match request.bounds {
            Some((low, high)) => format!(
                "sum({input}, {0}={low}..{high})",
                request.variable.unwrap_or("k")
            ),
            None => format!("sum({input}, {})", request.variable.unwrap_or("k")),
        },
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

/// Giac's text as one of our values.
///
/// The reply is read by our own parser, so a symbolic answer comes back as the
/// same tree the user could have typed: `(x-1)*(x+1)` stays a product, and
/// Giac's `list[-2,2]` becomes the device's `{-2, 2}`. An answer we cannot read
/// is an honest `Unparsed`, never a string on the screen.
fn parse_reply(reply: &str) -> Result<Answer, CasError> {
    let text = reply.trim();
    if text.is_empty() || text == "undef" || text.contains("infinity") || text == "inf" {
        return Err(CasError::Failed(reply.to_string()));
    }
    let normalised = normalise(text);
    // `seq` answers `1,4,9`: the values of a list, without the constructor.
    if has_top_level_comma(&normalised) {
        let items = split_top_level(&normalised);
        if items.len() > 1 {
            let mut values = Vec::with_capacity(items.len());
            for item in items {
                match parse_reply(item)? {
                    Answer::Value(value) => values.push(value),
                    // An element the device keeps symbolic stays a symbol here.
                    Answer::Symbolic(expression) => {
                        values.push(Number::Symbolic(Box::new(expression)));
                    }
                }
            }
            return Ok(Answer::Value(Number::List(values)));
        }
    }
    let expression = parse(&normalised).map_err(|_| CasError::Unparsed(reply.to_string()))?;

    // A reply that evaluates to a number is a value the calculator can show
    // directly; anything with a symbol in it stays a tree for the display.
    match evaluate(&expression, &Settings::default()) {
        Ok(Number::Symbolic(_)) | Err(_) => Ok(Answer::Symbolic(expression)),
        Ok(value) => Ok(Answer::Value(value)),
    }
}

fn has_top_level_comma(text: &str) -> bool {
    split_top_level(text).len() > 1
}

/// Splits on commas that are not inside brackets or braces.
fn split_top_level(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0_i32;
    let mut start = 0;
    for (index, character) in text.char_indices() {
        match character {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(text[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(text[start..].trim());
    parts
}

/// Our matrix `[1, 2; 3, 4]` as Giac writes it, `[[1,2],[3,4]]`.
fn giac_matrix(input: &str) -> Option<String> {
    let inner = input.strip_prefix('[')?.strip_suffix(']')?;
    if !inner.contains(';') {
        return None;
    }
    let rows: Vec<String> = inner
        .split(';')
        .map(|row| format!("[{}]", row.trim()))
        .collect();
    Some(format!("[{}]", rows.join(",")))
}

/// Giac's spelling to ours: its list constructor is written `list[...]`.
fn normalise(text: &str) -> String {
    match text.strip_prefix("list[") {
        // `list[-2,2]` is the device's `{-2, 2}`.
        Some(inner) => format!("{{{}}}", inner.strip_suffix(']').unwrap_or(inner)),
        None => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use study_calc_value::Expr;

    fn giac() -> Option<Giac> {
        let system = Giac::discover().ok()?;
        // A missing binary is not a test failure: it is a machine without Xcas.
        system.evaluate("1+1").ok().map(|_| system)
    }

    #[test]
    fn a_plain_number_comes_back_as_a_value() {
        assert_eq!(parse_reply("42"), Ok(Answer::Value(Number::integer(42))));
        assert_eq!(parse_reply("-7"), Ok(Answer::Value(Number::integer(-7))));
        assert_eq!(parse_reply("1/2"), Ok(Answer::Value(Number::exact(1, 2))));
        assert_eq!(parse_reply("1.5"), Ok(Answer::Value(Number::approx(1.5))));
    }

    #[test]
    fn a_symbolic_reply_comes_back_as_our_own_tree() {
        // Giac's product is read by our parser, not kept as text.
        let answer = parse_reply("(x-1)*(x+1)").expect("reads");
        let Answer::Symbolic(expression) = answer else {
            panic!("symbolic");
        };
        assert_eq!(expression.to_string(), "(x - 1) * (x + 1)");
        // An answer that is neither a number nor readable is refused, not shown.
        assert!(matches!(parse_reply("a:=1"), Err(CasError::Unparsed(_))));
    }

    #[test]
    fn a_solve_list_becomes_a_list_value() {
        // Now that the value can hold a list, `solve` answers one directly.
        let answer = parse_reply("list[-2,2]").expect("reads");
        let Answer::Value(number) = answer else {
            panic!("a list value, got {answer:?}");
        };
        assert_eq!(
            study_calc_value::format(&number, &Settings::default()),
            "{-2, 2}"
        );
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
        assert!(matches!(parse_reply("a:=1"), Err(CasError::Unparsed(_))));
        assert_eq!(
            parse_reply("sqrt(2)"),
            Ok(Answer::Symbolic(Expr::square_root(Expr::integer(2))))
        );
        assert_eq!(
            parse_reply("undef"),
            Err(CasError::Failed("undef".to_string()))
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
            bounds: None,
            point: None,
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
                bounds: None,
                point: None,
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
            bounds: None,
            point: None,
        });
        assert!(matches!(answer, Err(CasError::Failed(_))));
    }
}
