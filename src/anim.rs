//! Easing and animation helpers used by the slide renderers.

pub fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let t = clamp01(t);
    1.0 - (1.0 - t).powi(3)
}

pub fn ease_in_out_cubic(t: f32) -> f32 {
    let t = clamp01(t);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

pub fn ease_out_back(t: f32) -> f32 {
    let t = clamp01(t);
    let c1 = 1.70158_f32;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

/// Exponential ease-out, normalised so that `ease_out_expo(1) == 1`. Front-loaded: the
/// recording's stars and percentage count-ups cover ~75% of the value in the first fifth.
pub fn ease_out_expo(t: f32) -> f32 {
    let t = clamp01(t);
    (1.0 - 2f32.powf(-10.0 * t)) / (1.0 - 2f32.powf(-10.0))
}

/// Damped spring response, normalised so that `spring(0) == 0` and `spring(1) == 1`.
pub fn spring(t: f32) -> f32 {
    const K: f32 = 6.0;
    const W: f32 = 12.0;
    let t = clamp01(t);
    let raw = |t: f32| 1.0 - (-K * t).exp() * (W * t).cos();
    raw(t) / raw(1.0)
}

/// Clamped 0..1 progress of a beat that starts at `start` and lasts `dur` seconds.
pub fn prog(t: f32, start: f32, dur: f32) -> f32 {
    if dur <= 0.0 {
        return if t >= start { 1.0 } else { 0.0 };
    }
    clamp01((t - start) / dur)
}

/// `value * ease_out_cubic(p)` rounded and formatted with comma thousands separators.
pub fn count(value: u32, p: f32) -> String {
    count_frac(value, ease_out_cubic(p))
}

/// `value * frac` rounded and formatted with comma thousands separators (`frac` is already
/// eased, e.g. `ease_out_expo(p)`).
pub fn count_frac(value: u32, frac: f32) -> String {
    let n = (value as f64 * frac.clamp(0.0, 1.0) as f64).round() as u64;
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn count_groups_digits() {
        assert_eq!(count(10717, 1.0), "10,717");
        assert_eq!(count(10717, 0.0), "0");
        assert_eq!(count(999, 1.0), "999");
        assert_eq!(count(1000, 1.0), "1,000");
        assert_eq!(count(1234567, 1.0), "1,234,567");
    }

    #[test]
    fn ease_bounds() {
        type Ease = fn(f32) -> f32;
        let eases: [(&str, Ease); 5] = [
            ("ease_out_cubic", ease_out_cubic),
            ("ease_in_out_cubic", ease_in_out_cubic),
            ("ease_out_back", ease_out_back),
            ("spring", spring),
            ("ease_out_expo", ease_out_expo),
        ];
        for (name, f) in eases {
            assert!(f(0.0).abs() < 1e-4, "{name}(0) = {}", f(0.0));
            assert!((f(1.0) - 1.0).abs() < 1e-4, "{name}(1) = {}", f(1.0));
        }
    }

    #[test]
    fn expo_is_front_loaded_and_count_frac_formats() {
        // the stars/percent count-ups reach ~75% of the value a fifth of the way in
        assert!((ease_out_expo(0.2) - 0.75).abs() < 0.01);
        assert!(ease_out_expo(0.5) > ease_out_cubic(0.5));
        assert_eq!(count_frac(2_500_000, 1.0), "2,500,000");
        assert_eq!(count_frac(168, 0.5), "84");
        assert_eq!(count_frac(168, 0.0), "0");
        assert_eq!(count(10717, 0.5), count_frac(10717, ease_out_cubic(0.5)));
    }

    #[test]
    fn lerp_and_prog() {
        assert_eq!(lerp(2.0, 6.0, 0.5), 4.0);
        assert_eq!(prog(0.5, 1.0, 2.0), 0.0);
        assert_eq!(prog(2.0, 1.0, 2.0), 0.5);
        assert_eq!(prog(10.0, 1.0, 2.0), 1.0);
    }
}
