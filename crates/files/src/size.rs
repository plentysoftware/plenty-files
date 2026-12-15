//! Sizes in words, as 0.20.4 shows them (Fossify's `formatSize`): "0 B", "512 B", "1.2 kB", "41,2 GB" with powers of
//! 1000 and one decimal at most ("#,##0.#").

/// A size in bytes as words: "3.2 GB".
pub fn words(bytes: i64) -> String {
    if bytes <= 0 {
        return "0 B".into();
    }
    const UNITS: [&str; 7] = ["B", "kB", "MB", "GB", "TB", "PB", "EB"];
    let b = bytes as f64;
    let group = ((b.log10() / 3.0) as usize).min(UNITS.len() - 1);
    let value = b / 1000f64.powi(group as i32);
    format!(
        "{} {}",
        decimal(value),
        UNITS.get(group).copied().unwrap_or("B")
    )
}

/// "#,##0.#" with half-even rounding (Java's DecimalFormat).
fn decimal(v: f64) -> String {
    let tenths = round_half_even(v * 10.0);
    let whole = tenths / 10;
    let frac = tenths % 10;
    let digits = whole.to_string();
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(c);
    }
    if frac == 0 {
        grouped
    } else {
        format!("{grouped}.{frac}")
    }
}

fn round_half_even(x: f64) -> i64 {
    let f = x.floor();
    let d = x - f;
    let base = f as i64;
    if (d - 0.5).abs() < 1e-9 {
        if base % 2 == 0 {
            base
        } else {
            base + 1
        }
    } else if d > 0.5 {
        base + 1
    } else {
        base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_0_20_4() {
        assert_eq!(words(0), "0 B");
        assert_eq!(words(999), "999 B");
        assert_eq!(words(1000), "1 kB");
        assert_eq!(words(1_250), "1.2 kB");
        assert_eq!(words(1_350), "1.4 kB");
        assert_eq!(words(41_200_000_000), "41.2 GB");
        assert_eq!(words(620_000_000), "620 MB");
        assert_eq!(words(999_999), "1,000 kB");
    }
}
