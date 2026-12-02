//! The one piece all three demos share: a random curve and how to place it.
//!
//! y = a1*sin(f1*x + p1) + a2*sin(f2*x + p2) over x in [-10, 10], y in [-6, 6].

pub const X_MIN: f32 = -10.0;
pub const X_MAX: f32 = 10.0;
pub const Y_MIN: f32 = -6.0;
pub const Y_MAX: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wave {
    pub a1: f32,
    pub f1: f32,
    pub p1: f32,
    pub a2: f32,
    pub f2: f32,
    pub p2: f32,
}

impl Wave {
    pub fn random() -> Self {
        let mut rng = Rng::seeded();
        let amp = |rng: &mut Rng| 0.6 + rng.next() * 2.6;
        let freq = |rng: &mut Rng, lo: f32, hi: f32| lo + rng.next() * (hi - lo);
        Wave {
            a1: amp(&mut rng),
            f1: freq(&mut rng, 0.4, 1.6),
            p1: rng.next() * std::f32::consts::TAU,
            a2: amp(&mut rng) * 0.5,
            f2: freq(&mut rng, 1.4, 3.2),
            p2: rng.next() * std::f32::consts::TAU,
        }
    }

    pub fn y(&self, x: f32) -> f32 {
        self.a1 * (self.f1 * x + self.p1).sin() + self.a2 * (self.f2 * x + self.p2).sin()
    }

    pub fn label(&self) -> String {
        format!(
            "{:.1}*sin({:.1}x + {:.2}) + {:.1}*sin({:.1}x + {:.2})",
            self.a1, self.f1, self.p1, self.a2, self.f2, self.p2
        )
    }

    /// `n` points across the x range.
    pub fn sample(&self, n: usize) -> Vec<(f32, f32)> {
        (0..n)
            .map(|i| {
                let x = X_MIN + (X_MAX - X_MIN) * i as f32 / (n - 1) as f32;
                (x, self.y(x))
            })
            .collect()
    }
}

/// World point -> point in a `w` x `h` box, y flipped so +y is up.
pub fn map_to_box((x, y): (f32, f32), w: f32, h: f32) -> (f32, f32) {
    (
        (x - X_MIN) / (X_MAX - X_MIN) * w,
        (Y_MAX - y) / (Y_MAX - Y_MIN) * h,
    )
}

/// The grid as SVG path data, for the frameworks that draw strings.
pub fn grid_path(w: f32, h: f32) -> String {
    let mut d = String::new();
    for i in 0..=10 {
        let x = w * i as f32 / 10.0;
        d.push_str(&format!("M {x:.1} 0 L {x:.1} {h:.1} "));
    }
    for i in 0..=6 {
        let y = h * i as f32 / 6.0;
        d.push_str(&format!("M 0 {y:.1} L {w:.1} {y:.1} "));
    }
    d
}

/// The curve as SVG path data.
pub fn curve_path(wave: &Wave, w: f32, h: f32, n: usize) -> String {
    let mut d = String::new();
    for (i, p) in wave.sample(n).into_iter().enumerate() {
        let (x, y) = map_to_box(p, w, h);
        d.push_str(if i == 0 { "M " } else { "L " });
        d.push_str(&format!("{x:.1} {y:.1} "));
    }
    d
}

/// xorshift32 seeded from the clock: a randomize button needs no `rand` crate.
struct Rng(u32);

impl Rng {
    fn seeded() -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(1);
        Rng(nanos | 1)
    }

    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_stay_inside_the_box() {
        for _ in 0..20 {
            let wave = Wave::random();
            for p in wave.sample(50) {
                let (px, py) = map_to_box(p, 800.0, 500.0);
                assert!((0.0..=800.0).contains(&px), "{px}");
                assert!((0.0..=500.0).contains(&py), "{py}");
            }
        }
    }

    #[test]
    fn random_waves_differ() {
        assert_ne!(Wave::random().label(), Wave::random().label());
    }
}
