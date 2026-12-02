# study-calc-graph

The mathematics behind the Graphs app: windows, sampling, trace, zeros, minima and
maxima, intersections, slope and the definite integral. No drawing — the renderer
gets points, the UI decides pixels.

```rust
use study_calc_graph::{Curve, Window, sample};
use study_calc_parse::parse;
use study_calc_value::Settings;

let expression = parse("x^2-4").unwrap();
let curve = Curve::new(&expression, Settings::default());
let window = Window::standard();
let points = sample(&curve, &window, 600);
assert_eq!(study_calc_graph::zero(&curve, 0.0, 5.0).unwrap(), 2.0);
```

A `Curve` carries the document settings, so `sin(x)` is `1/2` at `x = 30` only in
degree mode. Values that the device would not plot (a pole, a root of a negative,
a symbolic answer) come back as `None`, which is what makes a graph break at a
pole instead of drawing a line through it.

Part of the `study-calc` workspace; not affiliated with Texas Instruments.
