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

use study_calc_eval::evaluate_str;
use study_calc_value::{format, AngleUnit, FloatMode, NumberMode, Settings};

const HELP: &str = "\
study-calc - a TI-Nspire work-alike, from the terminal

usage: study-calc [options] [expression...]
       ... | study-calc [options]        read expressions, one per line

options:
  --deg, --rad, --grad   angle unit (default: rad)
  --exact, --auto, --approx
                         Calculation Mode (default: auto, as the device)
  --float                Display Digits = Float (12 significant digits)
  --fix N                Display Digits = Fix N
  --sci N                Display Digits = Sci N
  -h, --help             this text
";

fn main() -> ExitCode {
    let mut settings = Settings::default();
    let mut expressions: Vec<String> = Vec::new();
    let mut args = std::env::args().skip(1);

    while let Some(argument) = args.next() {
        match argument.as_str() {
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

    if expressions.is_empty() {
        repl(&settings)
    } else {
        run_all(&expressions, &settings)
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
fn show(input: &str, settings: &Settings) -> bool {
    match evaluate_str(input, settings) {
        Ok(value) => {
            let mut out = io::stdout().lock();
            let _ = writeln!(out, "{}", format(&value, settings));
            true
        }
        Err(error) => {
            // The device puts its wording on the screen: `undef`, or the quoted
            // non-real message. Syntax and name errors are ours to phrase.
            let _ = writeln!(io::stderr().lock(), "{error}");
            false
        }
    }
}
