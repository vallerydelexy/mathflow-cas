# study-calc-eval

Evaluation for `study-calc`: expression in, value out, under the document's
settings — exact while the input is exact, approximate only when a function or
root forces it, angles in the document's unit.

```rust
use study_calc_eval::evaluate_str;
use study_calc_value::{format, Settings};

let setting = Settings::degrees();
let value = evaluate_str("sin(30)", &setting).unwrap();
assert_eq!(format(&value, &setting), "1/2");
```

Part of the `study-calc` workspace; not affiliated with Texas Instruments.
