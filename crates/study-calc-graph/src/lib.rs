//! Graph mathematics: the numbers behind the Graphs app, with no drawing in it.
//!
//! A [`Window`] is what the device calls the view; a [`Curve`] is a function
//! graph on it. Everything here is pure computation — sampling for the renderer,
//! trace, zeros, extrema, intersections, slope and the integral — so the same
//! code serves the NSH shell, the CLI and the tests.
//!
//! ```
//! use study_calc_graph::{Curve, Window};
//! use study_calc_parse::parse;
//! use study_calc_value::Settings;
//!
//! let expression = parse("x^2").expect("parses");
//! let curve = Curve::new(&expression, Settings::default());
//! let window = Window::standard();
//! assert_eq!(curve.at(2.0), Some(4.0));
//! assert_eq!(window.x_max, 10.0);
//! ```

#![deny(missing_docs)]

use num_traits::ToPrimitive;
use study_calc_eval::evaluate;
use study_calc_parse::Expr;
use study_calc_value::{Number, Settings};

/// Why a window or a computation is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GraphError {
    /// The window's bounds are the wrong way round or not finite.
    BadWindow,
    /// A bracket has no sign change, so there is nothing to bisect.
    NoBracket,
}

impl std::fmt::Display for GraphError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GraphError::BadWindow => f.write_str("the window is not a window"),
            GraphError::NoBracket => f.write_str("no sign change in that range"),
        }
    }
}

impl std::error::Error for GraphError {}

/// The visible rectangle, in graph units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    /// Left edge.
    pub x_min: f64,
    /// Right edge.
    pub x_max: f64,
    /// Bottom edge.
    pub y_min: f64,
    /// Top edge.
    pub y_max: f64,
}

impl Window {
    /// A window with the given edges; refuses one that is empty or not finite.
    pub fn new(x_min: f64, x_max: f64, y_min: f64, y_max: f64) -> Result<Self, GraphError> {
        let finite = [x_min, x_max, y_min, y_max]
            .iter()
            .all(|value| value.is_finite());
        if !finite || x_min >= x_max || y_min >= y_max {
            return Err(GraphError::BadWindow);
        }
        Ok(Window {
            x_min,
            x_max,
            y_min,
            y_max,
        })
    }

    /// The device's default window.
    #[must_use]
    pub fn standard() -> Self {
        Window {
            x_min: -10.0,
            x_max: 10.0,
            y_min: -6.7,
            y_max: 6.7,
        }
    }

    /// Width in graph units.
    #[must_use]
    pub fn width(&self) -> f64 {
        self.x_max - self.x_min
    }

    /// Height in graph units.
    #[must_use]
    pub fn height(&self) -> f64 {
        self.y_max - self.y_min
    }

    /// Whether a point is inside the window.
    #[must_use]
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x_min && x <= self.x_max && y >= self.y_min && y <= self.y_max
    }

    /// The window's pixels per graph unit.
    #[must_use]
    pub fn scale(&self, pixels_wide: u32, pixels_high: u32) -> (f64, f64) {
        (
            f64::from(pixels_wide) / self.width(),
            f64::from(pixels_high) / self.height(),
        )
    }
}

/// A point in graph units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    /// Horizontal position.
    pub x: f64,
    /// Vertical position.
    pub y: f64,
}

/// One function graph: an expression and the document settings it is read under.
#[derive(Clone, Copy, Debug)]
pub struct Curve<'a> {
    expression: &'a Expr,
    settings: Settings,
}

impl<'a> Curve<'a> {
    /// A curve of `expression` under `settings`.
    #[must_use]
    pub fn new(expression: &'a Expr, settings: Settings) -> Self {
        Curve {
            expression,
            settings,
        }
    }

    /// The value at `x`, or `None` where the device would plot nothing (a pole,
    /// a root of a negative, a symbolic answer).
    ///
    /// `shortcut: the variable is substituted by rebuilding the tree per sample,
    /// which is fine for 600 samples and wrong for a 60 fps trace drag; a real
    /// variable binding in the evaluator (P2's scope) replaces it.`
    #[must_use]
    pub fn at(&self, x: f64) -> Option<f64> {
        let substituted = substitute(self.expression, "x", x);
        match evaluate(&substituted, &self.settings) {
            Ok(Number::Exact(rational)) => rational.to_f64(),
            Ok(Number::Approx(value)) => Some(value),
            // A symbol, a complex value, a list or a matrix has no single y.
            Ok(Number::Symbolic(_))
            | Ok(Number::Complex(_))
            | Ok(Number::List(_))
            | Ok(Number::Quantity(_))
            | Ok(Number::Matrix(_))
            | Err(_) => None,
        }
    }
}

/// Replaces `x` with a numeric literal everywhere in the tree.
fn substitute(expression: &Expr, variable: &str, x: f64) -> Expr {
    let literal = Expr::Literal(study_calc_value::Literal::Decimal(format!("{x}")));
    match expression {
        Expr::Name(name) if name == variable => literal,
        Expr::Name(_) | Expr::Literal(_) => expression.clone(),
        Expr::Neg(inner) => Expr::Neg(Box::new(substitute(inner, variable, x))),
        Expr::Bin(op, left, right) => Expr::Bin(
            *op,
            Box::new(substitute(left, variable, x)),
            Box::new(substitute(right, variable, x)),
        ),
        Expr::Call(name, args) => Expr::Call(
            name.clone(),
            args.iter()
                .map(|arg| substitute(arg, variable, x))
                .collect(),
        ),
        Expr::List(items) => Expr::List(
            items
                .iter()
                .map(|item| substitute(item, variable, x))
                .collect(),
        ),
        Expr::Matrix(rows) => Expr::Matrix(
            rows.iter()
                .map(|row| {
                    row.iter()
                        .map(|cell| substitute(cell, variable, x))
                        .collect()
                })
                .collect(),
        ),
    }
}

/// `count` samples across the window's x range, `None` where the curve has no
/// value there.
#[must_use]
pub fn sample(curve: &Curve<'_>, window: &Window, count: usize) -> Vec<Option<Point>> {
    if count < 2 {
        return Vec::new();
    }
    (0..count)
        .map(|index| {
            let t = index as f64 / (count - 1) as f64;
            let x = window.x_min + t * window.width();
            curve.at(x).map(|y| Point { x, y })
        })
        .collect()
}

/// The traced point at `x`.
#[must_use]
pub fn trace(curve: &Curve<'_>, x: f64) -> Option<Point> {
    curve.at(x).map(|y| Point { x, y })
}

/// A zero of the curve inside `[from, to]`, by bisection on a sign change.
pub fn zero(curve: &Curve<'_>, from: f64, to: f64) -> Result<f64, GraphError> {
    bisect(&|x| curve.at(x), from, to)
}

/// Where two curves cross inside `[from, to]`.
pub fn intersect(
    first: &Curve<'_>,
    second: &Curve<'_>,
    from: f64,
    to: f64,
) -> Result<f64, GraphError> {
    bisect(
        &|x| match (first.at(x), second.at(x)) {
            (Some(a), Some(b)) => Some(a - b),
            _ => None,
        },
        from,
        to,
    )
}

fn bisect(f: &dyn Fn(f64) -> Option<f64>, from: f64, to: f64) -> Result<f64, GraphError> {
    let mut left = from;
    let mut right = to;
    let mut left_value = f(left).ok_or(GraphError::NoBracket)?;
    let right_value = f(right).ok_or(GraphError::NoBracket)?;
    if left_value == 0.0 {
        return Ok(left);
    }
    if right_value == 0.0 {
        return Ok(right);
    }
    if left_value.signum() == right_value.signum() {
        return Err(GraphError::NoBracket);
    }
    for _ in 0..200 {
        let middle = (left + right) / 2.0;
        let middle_value = f(middle).ok_or(GraphError::NoBracket)?;
        if middle_value == 0.0 || (right - left).abs() < 1e-12 {
            return Ok(middle);
        }
        if middle_value.signum() == left_value.signum() {
            left = middle;
            left_value = middle_value;
        } else {
            right = middle;
        }
    }
    Ok((left + right) / 2.0)
}

/// The lowest or highest point between `from` and `to`, found by golden-section
/// search on the curve's own values (the device's `Minimum`/`Maximum`).
pub fn extremum(curve: &Curve<'_>, from: f64, to: f64, highest: bool) -> Result<Point, GraphError> {
    let (mut left, mut right) = (from, to);
    let sign = if highest { 1.0 } else { -1.0 };
    let score = |x: f64| curve.at(x).map(|y| sign * y);
    if score(left).is_none() || score(right).is_none() {
        return Err(GraphError::NoBracket);
    }
    // Coarse scan first: a curve can have several extrema in the range.
    let steps = 200;
    let mut best = left;
    let mut best_value = f64::NEG_INFINITY;
    for index in 0..=steps {
        let x = left + (right - left) * index as f64 / steps as f64;
        if let Some(value) = score(x) {
            if value > best_value {
                best_value = value;
                best = x;
            }
        }
    }
    // Then refine around the best sample.
    let width = (right - left) / steps as f64;
    left = best - width;
    right = best + width;
    let ratio = (5.0_f64.sqrt() - 1.0) / 2.0;
    let mut a = right - ratio * (right - left);
    let mut b = left + ratio * (right - left);
    for _ in 0..200 {
        let (a_score, b_score) = (
            score(a).unwrap_or(f64::NEG_INFINITY),
            score(b).unwrap_or(f64::NEG_INFINITY),
        );
        if a_score > b_score {
            right = b;
            b = a;
            a = right - ratio * (right - left);
        } else {
            left = a;
            a = b;
            b = left + ratio * (right - left);
        }
        if (right - left).abs() < 1e-12 {
            break;
        }
    }
    let x = (left + right) / 2.0;
    curve
        .at(x)
        .map(|y| Point { x, y })
        .ok_or(GraphError::NoBracket)
}

/// The slope at `x`, a central difference (the device's `dy/dx`).
#[must_use]
pub fn derivative(curve: &Curve<'_>, x: f64) -> Option<f64> {
    let h = 1e-5 * (1.0 + x.abs());
    let left = curve.at(x - h)?;
    let right = curve.at(x + h)?;
    Some((right - left) / (2.0 * h))
}

/// The definite integral from `a` to `b` by Simpson's rule (the device's
/// `Integral`).
#[must_use]
pub fn integral(curve: &Curve<'_>, a: f64, b: f64, steps: usize) -> Option<f64> {
    let steps = if steps < 2 { 2 } else { steps + steps % 2 };
    let h = (b - a) / steps as f64;
    let mut total = curve.at(a)? + curve.at(b)?;
    for index in 1..steps {
        let x = a + h * index as f64;
        let value = curve.at(x)?;
        total += if index % 2 == 1 {
            4.0 * value
        } else {
            2.0 * value
        };
    }
    Some(total * h / 3.0)
}

/// `ZoomFit`: a window that frames the sampled points with a margin, keeping the
/// x range and rounding the y range outward to a readable step.
#[must_use]
pub fn fit(window: &Window, samples: &[Option<Point>]) -> Window {
    let mut low = f64::INFINITY;
    let mut high = f64::NEG_INFINITY;
    for point in samples.iter().flatten() {
        if point.y.is_finite() {
            low = low.min(point.y);
            high = high.max(point.y);
        }
    }
    if !low.is_finite() || !high.is_finite() {
        return *window;
    }
    let margin = ((high - low) * 0.1).max(0.5);
    let low = low - margin;
    let high = high + margin;
    Window {
        x_min: window.x_min,
        x_max: window.x_max,
        y_min: low,
        y_max: high,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use study_calc_parse::parse;

    fn curve_of<'a>(expression: &'a Expr) -> Curve<'a> {
        Curve::new(expression, Settings::default())
    }

    #[test]
    fn a_window_refuses_itself_when_it_is_backwards() {
        assert!(Window::new(0.0, 1.0, 0.0, 1.0).is_ok());
        assert_eq!(Window::new(1.0, 0.0, 0.0, 1.0), Err(GraphError::BadWindow));
        assert_eq!(
            Window::new(0.0, f64::INFINITY, 0.0, 1.0),
            Err(GraphError::BadWindow)
        );
    }

    #[test]
    fn sampling_covers_the_window() {
        let expression = parse("x^2").expect("parses");
        let curve = curve_of(&expression);
        let window = Window::new(-2.0, 2.0, -1.0, 5.0).expect("window");
        let samples = sample(&curve, &window, 5);
        assert_eq!(samples.len(), 5);
        assert_eq!(samples[0].map(|p| p.x), Some(-2.0));
        assert_eq!(samples[4].map(|p| p.x), Some(2.0));
        assert_eq!(samples[2].map(|p| p.y), Some(0.0));
    }

    #[test]
    fn the_curve_carries_the_document_settings() {
        // sin(30) is 1/2 only when the document is in degrees.
        let expression = parse("sin(x)").expect("parses");
        let degrees = Curve::new(&expression, Settings::degrees());
        assert!((degrees.at(30.0).expect("value") - 0.5).abs() < 1e-12);
        // 30 radians is not half of anything: the settings really are carried.
        let radians = curve_of(&expression);
        assert!((radians.at(30.0).expect("value") - 0.5).abs() > 0.1);
    }

    #[test]
    fn a_zero_is_found_between_a_sign_change() {
        let expression = parse("x^2-4").expect("parses");
        let curve = curve_of(&expression);
        let found = zero(&curve, 0.0, 5.0).expect("a zero");
        assert!((found - 2.0).abs() < 1e-9);
        assert_eq!(zero(&curve, 3.0, 5.0), Err(GraphError::NoBracket));
    }

    #[test]
    fn a_minimum_is_found() {
        let expression = parse("x^2-4").expect("parses");
        let curve = curve_of(&expression);
        let low = extremum(&curve, -5.0, 5.0, false).expect("a minimum");
        assert!(low.x.abs() < 1e-3, "{low:?}");
        assert!((low.y + 4.0).abs() < 1e-3, "{low:?}");
    }

    #[test]
    fn two_curves_intersect_where_they_meet() {
        let line = parse("x").expect("parses");
        let parabola = parse("x^2").expect("parses");
        let found =
            intersect(&curve_of(&line), &curve_of(&parabola), 0.5, 2.0).expect("a crossing");
        assert!((found - 1.0).abs() < 1e-9);
    }

    #[test]
    fn slope_and_integral_match_the_calculus() {
        let expression = parse("x^2").expect("parses");
        let curve = curve_of(&expression);
        // d/dx x^2 at 3 is 6.
        assert!((derivative(&curve, 3.0).expect("slope") - 6.0).abs() < 1e-4);
        // the integral of x^2 from 0 to 1 is 1/3.
        let area = integral(&curve, 0.0, 1.0, 100).expect("area");
        assert!((area - 1.0 / 3.0).abs() < 1e-6);
    }

    #[test]
    fn zoom_fit_frames_the_curve() {
        let expression = parse("x^2").expect("parses");
        let curve = curve_of(&expression);
        let window = Window::standard();
        let samples = sample(&curve, &window, 200);
        let fitted = fit(&window, &samples);
        assert_eq!(fitted.x_min, window.x_min);
        assert!(fitted.y_min <= 0.0);
        assert!(fitted.y_max > 100.0);
    }

    #[test]
    fn a_pole_has_no_value() {
        let expression = parse("1/x").expect("parses");
        let curve = curve_of(&expression);
        assert!(curve.at(0.0).is_none());
    }
}
