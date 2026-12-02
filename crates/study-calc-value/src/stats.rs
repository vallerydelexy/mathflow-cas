//! Distributions: the special functions behind `normPdf`, `normCdf`, `binomPdf`
//! and `chi2Cdf`.
//!
//! The device reports probabilities as decimals, so this works in `f64`; the two
//! places that matter for accuracy use series and continued fractions rather than
//! a table.

/// The error function, Abramowitz & Stegun 7.1.26, normalised so `erf(0)` is
/// exactly zero: the approximation's own value at the origin is divided out, which
/// moves every result by 5e-10 and keeps a probability printed to twelve digits
/// honest at the centre of the curve.
#[must_use]
pub fn erf(x: f64) -> f64 {
    fn shape(x: f64) -> f64 {
        let t = 1.0 / (1.0 + 0.327_591_1 * x);
        (((((1.061_405_429 * t - 1.453_152_027) * t) + 1.421_413_741) * t - 0.284_496_736) * t
            + 0.254_829_592)
            * t
    }
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let magnitude = x.abs();
    // The approximation's value at the origin, divided out so `erf(0)` is 0.
    let normaliser = {
        let t = 1.0;
        (((((1.061_405_429 * t - 1.453_152_027) * t) + 1.421_413_741) * t - 0.284_496_736) * t
            + 0.254_829_592)
            * t
    };
    sign * (1.0 - (shape(magnitude) / normaliser) * (-magnitude * magnitude).exp())
}

/// The standard normal density.
#[must_use]
pub fn normal_pdf(x: f64, mean: f64, standard_deviation: f64) -> f64 {
    let z = (x - mean) / standard_deviation;
    (-0.5 * z * z).exp() / (standard_deviation * (2.0 * std::f64::consts::PI).sqrt())
}

/// The standard normal cumulative distribution.
#[must_use]
pub fn normal_cdf(x: f64, mean: f64, standard_deviation: f64) -> f64 {
    let z = (x - mean) / (standard_deviation * std::f64::consts::SQRT_2);
    0.5 * (1.0 + erf(z))
}

/// The binomial probability of exactly `successes` out of `trials`.
pub fn binomial_pdf(successes: u64, trials: u64, probability: f64) -> f64 {
    if successes > trials {
        return 0.0;
    }
    let coefficient = binomial_coefficient(trials, successes);
    coefficient
        * probability.powi(successes as i32)
        * (1.0 - probability).powi((trials - successes) as i32)
}

/// `n choose k` as a float, computed without overflowing.
#[must_use]
pub fn binomial_coefficient(n: u64, k: u64) -> f64 {
    if k > n {
        return 0.0;
    }
    let k = k.min(n - k);
    let mut result = 1.0;
    for step in 0..k {
        result = result * (n - step) as f64 / (step + 1) as f64;
    }
    result
}

/// The regularized lower incomplete gamma `P(a, x)`, by series or continued
/// fraction depending on the argument.
#[must_use]
pub fn regularized_gamma(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x < a + 1.0 {
        // Series.
        let mut sum = 1.0 / a;
        let mut term = sum;
        let mut n = a;
        for _ in 0..500 {
            n += 1.0;
            term *= x / n;
            sum += term;
            if term.abs() < sum.abs() * 1e-15 {
                break;
            }
        }
        sum * (-x + a * x.ln() - log_gamma(a)).exp()
    } else {
        // Continued fraction for the upper tail.
        1.0 - upper_gamma_fraction(a, x)
    }
}

fn upper_gamma_fraction(a: f64, x: f64) -> f64 {
    let tiny = 1e-300;
    let mut b = x + 1.0 - a;
    let mut c = 1.0 / tiny;
    let mut d = 1.0 / b.max(tiny);
    let mut h = d;
    for step in 1..=500 {
        let step = f64::from(step);
        let an = -step * (step - a);
        b += 2.0;
        d = an * d + b;
        if d.abs() < tiny {
            d = tiny;
        }
        c = b + an / c;
        if c.abs() < tiny {
            c = tiny;
        }
        d = 1.0 / d;
        let delta = d * c;
        h *= delta;
        if (delta - 1.0).abs() < 1e-15 {
            break;
        }
    }
    (-x + a * x.ln() - log_gamma(a)).exp() * h
}

/// `ln Γ(x)`, Lanczos (g = 7, n = 9).
#[must_use]
pub fn log_gamma(x: f64) -> f64 {
    const COEFFICIENTS: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if x < 0.5 {
        return (std::f64::consts::PI / (std::f64::consts::PI * x).sin()).ln() - log_gamma(1.0 - x);
    }
    let x = x - 1.0;
    let mut a = COEFFICIENTS[0];
    let t = x + 7.5;
    for (index, coefficient) in COEFFICIENTS.iter().enumerate().skip(1) {
        a += coefficient / (x + index as f64);
    }
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + a.ln()
}

/// The regularized incomplete beta `I_x(a, b)`, by continued fraction.
#[must_use]
pub fn regularized_beta(x: f64, a: f64, b: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let front =
        (log_gamma(a + b) - log_gamma(a) - log_gamma(b) + a * x.ln() + b * (1.0 - x).ln()).exp();
    if x < (a + 1.0) / (a + b + 2.0) {
        front * beta_fraction(x, a, b) / a
    } else {
        1.0 - front * beta_fraction(1.0 - x, b, a) / b
    }
}

fn beta_fraction(x: f64, a: f64, b: f64) -> f64 {
    let tiny = 1e-300;
    let mut c = 1.0;
    let mut d = 1.0 - (a + b) * x / (a + 1.0);
    if d.abs() < tiny {
        d = tiny;
    }
    d = 1.0 / d;
    let mut h = d;
    for step in 1..=300 {
        let m = f64::from(step);
        let m2 = 2.0 * m;
        // Even step.
        let mut aa = m * (b - m) * x / ((a + m2 - 1.0) * (a + m2));
        d = 1.0 + aa * d;
        if d.abs() < tiny {
            d = tiny;
        }
        c = 1.0 + aa / c;
        if c.abs() < tiny {
            c = tiny;
        }
        d = 1.0 / d;
        h *= d * c;
        // Odd step.
        aa = -(a + m) * (a + b + m) * x / ((a + m2) * (a + m2 + 1.0));
        d = 1.0 + aa * d;
        if d.abs() < tiny {
            d = tiny;
        }
        c = 1.0 + aa / c;
        if c.abs() < tiny {
            c = tiny;
        }
        d = 1.0 / d;
        let delta = d * c;
        h *= delta;
        if (delta - 1.0).abs() < 1e-15 {
            break;
        }
    }
    h
}

/// The Student's t cumulative distribution, `P(T ≤ t)` with `df` freedom.
#[must_use]
pub fn student_t_cdf(t: f64, df: f64) -> f64 {
    let x = df / (df + t * t);
    let tail = 0.5 * regularized_beta(x, df / 2.0, 0.5);
    if t >= 0.0 {
        1.0 - tail
    } else {
        tail
    }
}

/// The χ² cumulative distribution, `P(X ≤ x)` with `df` freedom.
#[must_use]
pub fn chi_square_cdf(x: f64, df: f64) -> f64 {
    regularized_gamma(df / 2.0, x / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_normal_curve_has_the_textbook_values() {
        assert!((normal_pdf(0.0, 0.0, 1.0) - 0.398_942_280_401_432_7).abs() < 1e-12);
        assert!((normal_cdf(0.0, 0.0, 1.0) - 0.5).abs() < 1e-9);
        // A 95% interval is 1.96 standard deviations.
        assert!((normal_cdf(1.96, 0.0, 1.0) - 0.975).abs() < 1e-4);
        assert!((normal_cdf(-1.0, 0.0, 1.0) + normal_cdf(1.0, 0.0, 1.0) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn the_binomial_matches_its_definition() {
        // 3 of 5 at p = 0.5 is 10/32.
        assert!((binomial_pdf(3, 5, 0.5) - 10.0 / 32.0).abs() < 1e-12);
        assert!((binomial_pdf(6, 5, 0.5)).abs() < 1e-12);
        assert!((binomial_pdf(0, 3, 0.5) - 0.125).abs() < 1e-12);
    }

    #[test]
    fn chi_square_hits_the_published_percentiles() {
        // df = 3, the 95th percentile is 7.815.
        assert!((chi_square_cdf(7.815, 3.0) - 0.95).abs() < 1e-3);
        // df = 1, the median is 0.455.
        assert!((chi_square_cdf(0.455, 1.0) - 0.5).abs() < 1e-3);
    }

    #[test]
    fn student_t_hits_the_published_percentiles() {
        // df = 10, the 97.5th percentile is 2.228.
        assert!((student_t_cdf(2.228, 10.0) - 0.975).abs() < 1e-3);
        assert!((student_t_cdf(0.0, 10.0) - 0.5).abs() < 1e-6);
    }
}
