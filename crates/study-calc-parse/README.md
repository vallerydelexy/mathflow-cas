# study-calc-parse

The entry grammar of `study-calc`: the device's precedence (`^` above a leading
minus, right-associative), implicit multiplication (`2(3+4)`), exact decimal
literals (`1.5` is `3/2`) and function calls.

```rust
use study_calc_parse::parse;

assert_eq!(parse("2(3+4)").unwrap().to_string(), "2 * (3 + 4)");
assert_eq!(parse("-2^2").unwrap().to_string(), "-(2 ^ 2)");
```

Part of the `study-calc` workspace; not affiliated with Texas Instruments.
