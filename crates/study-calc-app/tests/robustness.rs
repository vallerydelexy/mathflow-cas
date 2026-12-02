//! Guards that do not need a human to decide the expected answer: typed input
//! must never panic, and printing must re-read as the same expression.

use std::panic::{catch_unwind, AssertUnwindSafe};

use study_calc_eval::evaluate_str;
use study_calc_parse::parse;
use study_calc_value::{format, Settings};

/// A small deterministic generator, so a failure is reproducible.
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    fn pick<'a>(&mut self, options: &[&'a str]) -> &'a str {
        options[(self.next() as usize) % options.len()]
    }
}

const PIECES: &[&str] = &[
    "0", "1", "2", "3", "7", "10", "0.5", "1.25", "2E3", "1e-4", "(", ")", "+", "-", "*", "/", "^",
    "sin", "cos", "tan", "sqrt", "abs", "pi", "e", ",", ".", "#", "x", " ",
];

#[test]
fn typed_input_never_panics() {
    let settings = Settings::default();
    let mut rng = Rng(0x9E37_79B9);
    for _ in 0..20_000 {
        let length = 1 + (rng.next() as usize) % 12;
        let mut input = String::new();
        for _ in 0..length {
            input.push_str(rng.pick(PIECES));
        }
        let attempt = catch_unwind(AssertUnwindSafe(|| {
            if let Ok(value) = evaluate_str(&input, &settings) {
                let _ = format(&value, &settings);
            }
        }));
        assert!(attempt.is_ok(), "input panicked: {input:?}");
    }
}

#[test]
fn printing_re_reads_as_the_same_value() {
    let settings = Settings::default();
    let mut rng = Rng(0x1234_5678);
    let mut printed = 0;

    for _ in 0..5_000 {
        let length = 1 + (rng.next() as usize) % 10;
        let mut input = String::new();
        for _ in 0..length {
            input.push_str(rng.pick(PIECES));
        }
        let Ok(expression) = parse(&input) else {
            continue;
        };
        let Ok(first) = evaluate_str(&input, &settings) else {
            continue;
        };

        // Whatever the parser prints must mean the same thing when typed back.
        let text = expression.to_string();
        let Ok(again) = evaluate_str(&text, &settings) else {
            panic!("printed form of {input:?} does not re-read: {text:?}");
        };
        assert_eq!(
            format(&first, &settings),
            format(&again, &settings),
            "printed form of {input:?} changed the value: {text:?}"
        );
        printed += 1;
    }

    assert!(printed > 100, "only {printed} expressions were comparable");
}
