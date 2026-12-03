//! Runs every fixture case in `fixtures/` through the engine and compares the
//! display text. This is the phase gate: a numbers change shows up here.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use study_calc_eval::{evaluate_input, evaluate_str};
use study_calc_giac::Giac;
use study_calc_parse::parse;
use study_calc_value::{format, AngleUnit, Base, FloatMode, NumberMode, Settings};

#[derive(Deserialize)]
struct FixtureFile {
    #[serde(default)]
    case: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    input: String,
    /// The display text this input must produce. Absent when `error` is set.
    #[serde(default)]
    expected: Option<String>,
    /// When set, the input must fail and the message must contain this text.
    #[serde(default)]
    error: Option<String>,
    /// This case is answered by the algebra system, so it is skipped without one.
    #[serde(default)]
    cas: bool,
    angle: Option<String>,
    base: Option<String>,
    mode: Option<String>,
    float: Option<String>,
}

impl Case {
    fn settings(&self) -> Settings {
        let mut settings = Settings::default();
        if let Some(angle) = &self.angle {
            settings.angle = match angle.as_str() {
                "deg" | "degree" | "degrees" => AngleUnit::Degree,
                "grad" | "gradian" => AngleUnit::Gradian,
                "rad" | "radian" => AngleUnit::Radian,
                other => panic!("fixture: unknown angle '{other}' in '{}'", self.input),
            };
        }
        if let Some(mode) = &self.mode {
            settings.mode = match mode.as_str() {
                "approx" | "approximate" => NumberMode::Approximate,
                "exact" => NumberMode::Exact,
                "auto" => NumberMode::Auto,
                other => panic!("fixture: unknown mode '{other}' in '{}'", self.input),
            };
        }
        if let Some(base) = &self.base {
            settings.base = match base.as_str() {
                "dec" | "decimal" => Base::Decimal,
                "bin" | "binary" => Base::Binary,
                "oct" | "octal" => Base::Octal,
                "hex" | "hexadecimal" => Base::Hex,
                other => panic!("fixture: unknown base '{other}' in '{}'", self.input),
            };
        }
        if let Some(float) = &self.float {
            settings.float = if let Some(digits) = float.strip_prefix("fix") {
                FloatMode::Fix(digits.parse().expect("fixture: digits after fix"))
            } else if let Some(digits) = float.strip_prefix("sci") {
                FloatMode::Sci(digits.parse().expect("fixture: digits after sci"))
            } else if float == "auto" {
                FloatMode::Auto
            } else {
                panic!("fixture: unknown float '{float}' in '{}'", self.input);
            };
        }
        settings
    }
}

fn fixture_files() -> Vec<PathBuf> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut files: Vec<PathBuf> = fs::read_dir(&directory)
        .unwrap_or_else(|error| panic!("fixtures at {}: {error}", directory.display()))
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "toml")
        })
        .collect();
    files.sort();
    files
}

#[test]
fn fixtures_hold() {
    let mut checked = 0;
    let mut failures = Vec::new();

    for file in fixture_files() {
        let name = file
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let text = fs::read_to_string(&file).expect("fixture file is readable");
        let parsed: FixtureFile =
            toml::from_str(&text).unwrap_or_else(|error| panic!("{}: {error}", file.display()));

        for case in parsed.case {
            checked += 1;
            let settings = case.settings();
            let outcome = if case.cas {
                match Giac::discover() {
                    Ok(mut system) => evaluate_input(&case.input, &settings, &mut system),
                    // No Xcas on this machine: the case is not checked, not failed.
                    Err(_) => continue,
                }
            } else {
                evaluate_str(&case.input, &settings)
            };

            match (case.error.as_deref(), outcome) {
                (Some(wanted), Err(error)) => {
                    let message = error.to_string();
                    if !message.contains(wanted) {
                        failures.push(format!(
                            "{name}: '{}' -> Error: {message}, expected an error containing '{wanted}'",
                            case.input
                        ));
                    }
                }
                (Some(wanted), Ok(value)) => failures.push(format!(
                    "{name}: '{}' -> '{}', expected an error containing '{wanted}'",
                    case.input,
                    format(&value, &settings)
                )),
                (None, Err(error)) => failures.push(format!(
                    "{name}: '{}' -> Error: {error}, expected '{}'",
                    case.input,
                    case.expected.as_deref().unwrap_or_default()
                )),
                (None, Ok(value)) => {
                    let shown = format(&value, &settings);
                    let expected = case.expected.as_deref().unwrap_or_default();
                    if shown != expected {
                        failures.push(format!(
                            "{name}: '{}' -> '{shown}', expected '{expected}'",
                            case.input
                        ));
                        continue;
                    }
                    // The corpus also guards the printing contract: what the
                    // parser prints must mean what was typed. A command answered
                    // by the algebra system prints as a call, so it is exempt.
                    if case.cas {
                        continue;
                    }
                    let Ok(expression) = parse(&case.input) else {
                        continue;
                    };
                    let printed = expression.to_string();
                    match evaluate_str(&printed, &settings) {
                        Ok(again) if format(&again, &settings) == shown => {}
                        Ok(again) => failures.push(format!(
                            "{name}: '{}' prints as '{printed}', which is '{}' not '{shown}'",
                            case.input,
                            format(&again, &settings)
                        )),
                        Err(error) => failures.push(format!(
                            "{name}: '{}' prints as '{printed}', which does not re-read: {error}",
                            case.input
                        )),
                    }
                }
            }
        }
    }

    if !failures.is_empty() {
        panic!(
            "{} of {checked} fixtures failed:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }
    assert!(checked > 0, "no fixtures were found");
    println!("{checked} fixtures hold");
}
