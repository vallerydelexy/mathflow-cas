//! Distributions: the special functions behind `normPdf`, `normCdf`, `binomPdf`
//! and `chi2Cdf`.
//!
//! The device reports probabilities as decimals, so this works in `f64`; the two
//! places that matter for accuracy use series and continued fractions rather than
//! a table.

/// The error function.
///
/// Inside `|x| < 3` this is the Maclaurin series, which converges to full double
/// precision in about forty terms — the region every ordinary probability lives
/// in. Beyond it the complementary asymptotic is used; the tails are below 2e-5
/// there, so its 1e-7 relative error cannot show on a twelve-digit screen.
#[must_use]
pub fn erf(x: f64) -> f64 {
    if x.abs() < 3.0 {
        series_erf(x)
    } else {
        let sign = if x < 0.0 { -1.0 } else { 1.0 };
        sign * (1.0 - asymptotic_erfc(x.abs()))
    }
}

/// `2/√π · Σ (-1)ⁿ x^(2n+1) / (n! (2n+1))`, term by term.
fn series_erf(x: f64) -> f64 {
    let two_over_root_pi = 2.0 / std::f64::consts::PI.sqrt();
    let x_squared = x * x;
    let mut term = x;
    let mut sum = x;
    let mut step = 0_u32;
    loop {
        step += 1;
        term *= -x_squared * f64::from(2 * step - 1) / (f64::from(step) * f64::from(2 * step + 1));
        sum += term;
        if term.abs() < sum.abs() * 1e-17 || step > 300 {
            break;
        }
    }
    two_over_root_pi * sum
}

/// `erfc` in the tail, Numerical Recipes' rational form (relative error 1.2e-7).
fn asymptotic_erfc(x: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.5 * x);
    let poly = -x * x - 1.265_512_23
        + t * (1.000_023_68
            + t * (0.374_091_96
                + t * (0.096_784_18
                    + t * (-0.186_288_06
                        + t * (0.278_868_07
                            + t * (-1.135_203_98
                                + t * (1.488_515_87 + t * (-0.822_152_23 + t * 0.170_872_77))))))));
    t * poly.exp()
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

/// The inverse of [`normal_cdf`]: the value with `area` of the curve below it,
/// by bisection on a bracket the impossible tails cannot leave.
#[must_use]
pub fn normal_inv(area: f64, mean: f64, standard_deviation: f64) -> f64 {
    // Half the curve is below the mean, exactly: bisection would return the
    // bracket's rounding noise (-2.8e-13) instead of zero.
    if (area - 0.5).abs() < 1e-15 {
        return mean;
    }
    let mut low = mean - 40.0 * standard_deviation;
    let mut high = mean + 40.0 * standard_deviation;
    for _ in 0..200 {
        let middle = (low + high) / 2.0;
        if normal_cdf(middle, mean, standard_deviation) < area {
            low = middle;
        } else {
            high = middle;
        }
        if (high - low).abs() < 1e-12 {
            break;
        }
    }
    (low + high) / 2.0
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

/// `Γ(x)`, exact for whole numbers (where it is `(x-1)!`) and by Lanczos
/// otherwise.
#[must_use]
pub fn gamma(x: f64) -> f64 {
    if x <= 0.0 && x.fract() == 0.0 {
        return f64::INFINITY;
    }
    log_gamma(x).exp()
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
        // Φ(1.96) is 0.9750021…, not 0.975: 0.975 is Φ(1.9599640…).
        assert!((normal_cdf(1.96, 0.0, 1.0) - 0.975_002_104_851_779_5).abs() < 1e-12);
        assert!((normal_cdf(-1.0, 0.0, 1.0) + normal_cdf(1.0, 0.0, 1.0) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn the_inverse_normal_undoes_the_curve() {
        // The 97.5th percentile is 1.96 standard deviations.
        assert!((normal_inv(0.975, 0.0, 1.0) - 1.959_963_984_540_054).abs() < 1e-9);
        assert!((normal_inv(0.5, 0.0, 1.0)).abs() < 1e-9);
        // With moments, the same area moves with them.
        assert!((normal_inv(0.5, 10.0, 2.0) - 10.0).abs() < 1e-9);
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
