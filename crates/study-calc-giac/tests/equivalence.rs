//! The device's CAS does not print what Giac prints, so answers are compared by
//! meaning: two expressions are equivalent when their difference simplifies to
//! zero. This is the plan's rule for P1, and the reason `factor` ordering or
//! `3*x^2` versus `3x²` can never fail the suite on formatting alone.

use study_calc_cas::{Answer, Cas, CasError, Command, Request};
use study_calc_giac::Giac;

fn system() -> Option<Giac> {
    let system = Giac::discover().ok()?;
    // No Xcas on this machine: the test is skipped, not failed.
    let mut probe = Giac::discover().ok()?;
    match probe.run(Request {
        command: Command::Simplify,
        input: "1+1",
        variable: None,
        bounds: None,
        point: None,
    }) {
        Ok(_) => Some(system),
        Err(CasError::Unavailable(_)) => None,
        Err(other) => panic!("giac is present but broken: {other}"),
    }
}

/// `a ≡ b` when `simplify(a - (b))` is zero.
fn equivalent(system: &mut Giac, a: &str, b: &str) -> bool {
    let difference = format!("({a}) - ({b})");
    match system.run(Request {
        command: Command::Simplify,
        input: &difference,
        variable: None,
        bounds: None,
        point: None,
    }) {
        Ok(Answer::Value(value)) => value.is_zero(),
        Ok(Answer::Symbolic(expression)) => expression.to_string().trim() == "0",
        Err(error) => panic!("simplify({difference}) failed: {error}"),
    }
}

#[test]
fn cas_answers_are_equivalent_where_it_matters() {
    let Some(mut system) = system() else {
        eprintln!("no giac on this machine; skipping the equivalence suite");
        return;
    };

    let cases: &[(&str, &str, &str)] = &[
        // (command, input, what the answer must be equal to)
        ("factor", "x^2-1", "(x-1)*(x+1)"),
        ("factor", "x^2+2*x+1", "(x+1)^2"),
        ("expand", "(x+1)^2", "x^2+2*x+1"),
        ("expand", "(x-1)*(x+1)", "x^2-1"),
        ("simplify", "(x^2-1)/(x-1)", "x+1"),
        ("simplify", "sin(x)^2+cos(x)^2", "1"),
        ("diff", "x^3", "3*x^2"),
        ("diff", "sin(x)", "cos(x)"),
        ("integrate", "x^2", "x^3/3"),
        ("integrate", "2*x", "x^2"),
    ];

    for (command, input, expected) in cases {
        let parsed = Command::ALL
            .iter()
            .copied()
            .find(|candidate| candidate.name() == *command)
            .unwrap_or_else(|| panic!("unknown command {command}"));
        let answer = system
            .run(Request {
                command: parsed,
                input,
                variable: Some("x"),
                bounds: None,
                point: None,
            })
            .unwrap_or_else(|error| panic!("{command} {input}: {error}"));

        let answer_text = match answer {
            Answer::Value(value) => study_calc_value::format(&value, &Default::default()),
            Answer::Symbolic(expression) => expression.to_string(),
        };
        assert!(
            equivalent(&mut system, &answer_text, expected),
            "{command}({input}) answered {answer_text}, which is not equivalent to {expected}"
        );
    }
}
