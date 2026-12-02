# study-calc-value

The number model of [`study-calc`](https://github.com/): exact integers and
fractions, approximations printed to the device's 14 significant digits, the
document settings that decide the format, and the display function every other
crate renders through.

```rust
use study_calc_value::{format, Number, Settings};

let third = Number::exact(1, 3);
let sixth = Number::exact(1, 6);
assert_eq!(format(&third.add(&sixth), &Settings::default()), "1/2");
assert_eq!(format(&Number::approx(std::f64::consts::PI), &Settings::default()), "3.1415926535898");
```

Part of the `study-calc` workspace; not affiliated with Texas Instruments.
