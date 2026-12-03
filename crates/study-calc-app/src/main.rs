//! The `study-calc` binary: an entry line for the engine, before any window
//! exists.
//!
//! ```text
//! study-calc "1/3+1/6"           -> 1/2
//! study-calc --deg "sin(30)"     -> 1/2
//! echo "2(3+4)" | study-calc     -> 14
//! ```

use std::io::{self, BufRead, Write};
use std::process::ExitCode;

use study_calc_cas::{Answer, Cas, Command, Request};
use study_calc_eval::{evaluate_input, evaluate_str};
use study_calc_giac::Giac;
use study_calc_value::{format, AngleUnit, Base, FloatMode, NumberMode, Settings};

const HELP: &str = "\
study-calc - a TI-Nspire work-alike, from the terminal

usage: study-calc [options] [expression...]
       ... | study-calc [options]        read expressions, one per line

options:
  --deg, --rad, --grad   angle unit (default: rad)
  --exact, --auto, --approx
                         Calculation Mode (default: auto, as the device)
  --cas <command>        ask the algebra system: simplify, expand, factor,
                         solve, diff, integrate or approx
  --var <name>           the variable those commands work on (default: x)
  --base dec|bin|oct|hex how integers print (default: dec)
  --float                Display Digits = Float (12 significant digits)
  --fix N                Display Digits = Fix N
  --sci N                Display Digits = Sci N
  -h, --help             this text
";

fn main() -> ExitCode {
    let mut settings = Settings::default();
    let mut expressions: Vec<String> = Vec::new();
    let mut cas: Option<Command> = None;
    let mut variable: Option<String> = None;
    let mut args = std::env::args().skip(1);

    while let Some(argument) = args.next() {
        match argument.as_str() {
            "--cas" => {
                let Some(name) = args.next() else {
                    eprintln!("error: --cas needs a command");
                    return ExitCode::FAILURE;
                };
                let Some(command) = Command::ALL.iter().copied().find(|c| c.name() == name) else {
                    eprintln!("error: unknown cas command {name}");
                    return ExitCode::FAILURE;
                };
                cas = Some(command);
            }
            "--var" => {
                variable = args.next();
            }
            "--base" => {
                let Some(name) = args.next() else {
                    eprintln!("error: --base needs dec, bin, oct or hex");
                    return ExitCode::FAILURE;
                };
                settings.base = match name.as_str() {
                    "dec" | "decimal" => Base::Decimal,
                    "bin" | "binary" => Base::Binary,
                    "oct" | "octal" => Base::Octal,
                    "hex" | "hexadecimal" => Base::Hex,
                    other => {
                        eprintln!("error: unknown base {other}");
                        return ExitCode::FAILURE;
                    }
                };
            }
            "--deg" => settings.angle = AngleUnit::Degree,
            "--rad" => settings.angle = AngleUnit::Radian,
            "--grad" => settings.angle = AngleUnit::Gradian,
            "--exact" => settings.mode = NumberMode::Exact,
            "--auto" => settings.mode = NumberMode::Auto,
            "--float" => settings.float = FloatMode::Auto,
            "--approx" => settings.mode = NumberMode::Approximate,
            "--fix" | "--sci" => {
                let Some(digits) = args.next().and_then(|value| value.parse::<u8>().ok()) else {
                    eprintln!("error: {} needs a digit count from 0 to 255", argument);
                    return ExitCode::FAILURE;
                };
                settings.float = if argument == "--fix" {
                    FloatMode::Fix(digits)
                } else {
                    FloatMode::Sci(digits)
                };
            }
            "-h" | "--help" => {
                println!("{HELP}");
                return ExitCode::SUCCESS;
            }
            // Anything else is an expression: `--2` is minus minus two.
            expression => expressions.push(expression.to_string()),
        }
    }

    match cas {
        // The device's default variable is x; --var names another.
        Some(command) => {
            let variable = if command.takes_variable() {
                Some(variable.unwrap_or_else(|| "x".to_string()))
            } else {
                variable
            };
            run_cas(command, variable.as_deref(), &expressions, &settings)
        }
        None if expressions.is_empty() => repl(&settings),
        None => run_all(&expressions, &settings),
    }
}

/// Splits a command's arguments on the commas that are not inside brackets, so
/// `integrate(x^2, x, 0, 1)` gives four of them.
fn split_arguments(body: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0_i32;
    let mut start = 0;
    for (index, character) in body.char_indices() {
        match character {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(body[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(body[start..].trim());
    parts
}

/// `name(…)` when `name` is a command the algebra system offers.
fn cas_entry(input: &str) -> Option<(Command, &str)> {
    let open = input.find('(')?;
    // The device's signs name the same commands; a bare `sum(...)` stays the
    // list function the evaluator already has.
    let typed = input[..open].trim();
    let by_sign = matches!(typed, "∫" | "Σ" | "∑");
    let name = match typed {
        "∫" => "integrate",
        "Σ" | "∑" => "sum",
        other => other,
    };
    if !by_sign && study_calc_eval::function(name).is_some() {
        return None;
    }
    let command = Command::ALL
        .iter()
        .copied()
        .find(|candidate| candidate.name() == name)?;
    let body = input[open + 1..].strip_suffix(')')?;
    Some((command, body))
}

/// Runs the algebra system over each expression and prints its answer.
fn run_cas(
    command: Command,
    variable: Option<&str>,
    expressions: &[String],
    settings: &Settings,
) -> ExitCode {
    if expressions.is_empty() {
        eprintln!("error: --cas needs an expression");
        return ExitCode::FAILURE;
    }
    let mut system = match Giac::discover() {
        Ok(system) => system,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let mut failed = false;
    for input in expressions {
        let request = Request {
            command,
            input,
            variable,
            bounds: None,
            point: None,
        };
        match system.run(request) {
            Ok(Answer::Value(value)) => println!("{}", format(&value, settings)),
            Ok(Answer::Symbolic(expression)) => println!("{expression}"),
            Err(error) => {
                eprintln!("{error}");
                failed = true;
            }
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn repl(settings: &Settings) -> ExitCode {
    let stdin = io::stdin();
    let mut failed = false;
    for line in stdin.lock().lines() {
        let Ok(line) = line else {
            eprintln!("error: cannot read input");
            return ExitCode::FAILURE;
        };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if !show(line, settings) {
            failed = true;
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn run_all(expressions: &[String], settings: &Settings) -> ExitCode {
    let mut failed = false;
    for expression in expressions {
        if !show(expression, settings) {
            failed = true;
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// Evaluates one line and prints it; returns whether it worked.
///
/// With an algebra system installed, commands like `factor(x^2-1)` typed at the
/// entry line go to it; without one they are unknown names, as on a CAS-less
/// device.
fn show(input: &str, settings: &Settings) -> bool {
    // A command's argument goes to the algebra system as written: `solve(x^2-4=0)`
    // has an `=` our entry grammar does not read.
    if let (Some((command, body)), Ok(mut system)) = (cas_entry(input), Giac::discover()) {
        let arguments = split_arguments(body);
        // `lim(f, x, a)` takes a point; the others take bounds.
        let (text, variable, bounds, point) = match (command.takes_variable(), arguments.len()) {
            (true, 4) => (
                arguments[0],
                Some(arguments[1]),
                Some((arguments[2], arguments[3])),
                None,
            ),
            (true, 3) if command == Command::Limit => {
                (arguments[0], Some(arguments[1]), None, Some(arguments[2]))
            }
            (true, 2..=3) => (arguments[0], Some(arguments[1]), None, None),
            (true, _) => (body.trim(), Some("x"), None, None),
            (false, _) => (body.trim(), None, None, None),
        };
        let answer = system.run(Request {
            command,
            input: text,
            variable,
            bounds,
            point,
        });
        return match answer {
            Ok(Answer::Value(value)) => {
                let _ = writeln!(io::stdout().lock(), "{}", format(&value, settings));
                true
            }
            Ok(Answer::Symbolic(symbol)) => {
                let _ = writeln!(io::stdout().lock(), "{symbol}");
                true
            }
            Err(error) => {
                let _ = writeln!(io::stderr().lock(), "{error}");
                false
            }
        };
    }
    let answer = match Giac::discover() {
        Ok(mut system) => {
            evaluate_input(input, settings, &mut system).map_err(|error| error.to_string())
        }
        // Without an algebra system the engine still answers arithmetic; the
        // CAS commands are unknown names, as they are on a CAS-less device.
        Err(_) => evaluate_str(input, settings).map_err(|error| error.to_string()),
    };
    match answer {
        Ok(value) => {
            let mut out = io::stdout().lock();
            let _ = writeln!(out, "{}", format(&value, settings));
            true
        }
        Err(error) => {
            let _ = writeln!(io::stderr().lock(), "{error}");
            false
        }
    }
}
