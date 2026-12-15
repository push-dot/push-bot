use crate::shared::utils::text::is_js_space;

pub fn with_commas(n: i64) -> String {
    let digits = n.abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if n < 0 {
        out.push('-');
    }
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

pub fn js_round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    }
}

pub fn to_fixed(x: f64, digits: usize) -> String {
    let exact = format!("{:.80}", x.abs());
    let (whole, fraction) = exact.split_once('.').unwrap_or((&exact, ""));
    let mut kept: Vec<u8> = format!("{whole}{}", &fraction[..digits]).into_bytes();
    if fraction.as_bytes()[digits] >= b'5' {
        let mut at = kept.len();
        loop {
            if at == 0 {
                kept.insert(0, b'1');
                break;
            }
            at -= 1;
            if kept[at] == b'9' {
                kept[at] = b'0';
            } else {
                kept[at] += 1;
                break;
            }
        }
    }
    let kept = String::from_utf8(kept).unwrap_or_default();
    let (whole, fraction) = kept.split_at(kept.len() - digits);
    let sign = if x < 0.0 { "-" } else { "" };
    if digits == 0 {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{fraction}")
    }
}

pub fn json_number(n: f64) -> serde_json::Value {
    if n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0 {
        serde_json::Value::from(n as i64)
    } else {
        serde_json::Value::from(n)
    }
}

pub fn js_text(n: f64) -> String {
    if n == 0.0 {
        return "0".into();
    }
    if n.is_nan() {
        return "NaN".into();
    }
    if n.is_infinite() {
        return if n > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if (1e-6..1e21).contains(&n.abs()) {
        return format!("{n}");
    }
    let exp = format!("{n:e}");
    match exp.split_once('e') {
        Some((mantissa, power)) if !power.starts_with('-') => format!("{mantissa}e+{power}"),
        _ => exp,
    }
}

pub fn js_number(text: &str) -> f64 {
    let text = text.trim_matches(is_js_space);
    if text.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)] {
        if let Some(digits) = text.strip_prefix(prefix) {
            return u64::from_str_radix(digits, radix).map_or(f64::NAN, |n| n as f64);
        }
    }
    let unsigned = text.trim_start_matches(['+', '-']);
    if unsigned == "Infinity" && text.len() - unsigned.len() <= 1 {
        return if text.starts_with('-') { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    if text.chars().any(|c| c.is_alphabetic() && !matches!(c, 'e' | 'E')) {
        return f64::NAN;
    }
    text.parse().unwrap_or(f64::NAN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_group_thousands() {
        assert_eq!(with_commas(0), "0");
        assert_eq!(with_commas(999), "999");
        assert_eq!(with_commas(1_000), "1,000");
        assert_eq!(with_commas(1_284), "1,284");
        assert_eq!(with_commas(-12_345), "-12,345");
    }

    #[test]
    fn a_number_reads_as_javascript_writes_it() {
        assert_eq!(js_text(-0.0), "0");
        assert_eq!(js_text(3.0), "3");
        assert_eq!(js_text(0.5), "0.5");
        assert_eq!(js_text(-2.25), "-2.25");
        assert_eq!(js_text(1e21), "1e+21");
        assert_eq!(js_text(1.5e-7), "1.5e-7");
        assert_eq!(js_text(1e-7), "1e-7");
        assert_eq!(js_text(f64::NAN), "NaN");
        assert_eq!(js_text(f64::NEG_INFINITY), "-Infinity");
    }

    #[test]
    fn rounding_takes_the_larger_of_two_equally_near_integers() {
        assert_eq!([2.5, 2.4999, -2.5, -2.6, 0.0].map(js_round), [3.0, 2.0, -2.0, -3.0, 0.0]);
    }

    #[test]
    fn a_string_reads_as_a_number_as_js_number_reads_it() {
        assert_eq!(
            [" 4 ", "", "0x1A", "1e1", "-Infinity"].map(js_number),
            [4.0, 0.0, 26.0, 10.0, f64::NEG_INFINITY]
        );
        assert!(["x", "inf", "1-2", "NaN"].map(js_number).iter().all(|n| n.is_nan()));
    }

    #[test]
    fn a_whole_number_goes_to_json_as_js_writes_it() {
        assert_eq!(json_number(3.0).to_string(), "3");
        assert_eq!(json_number(2.5).to_string(), "2.5");
    }

    #[test]
    fn to_fixed_rounds_the_exact_value_half_up() {
        assert_eq!(to_fixed(1.25, 1), "1.3");
        assert_eq!(to_fixed(1.05, 1), "1.1");
        assert_eq!(to_fixed(0.15, 1), "0.1");
        assert_eq!(to_fixed(9.96, 1), "10.0");
        assert_eq!(to_fixed(312.0, 0), "312");
        assert_eq!(to_fixed(-1.25, 1), "-1.3");
    }
}
