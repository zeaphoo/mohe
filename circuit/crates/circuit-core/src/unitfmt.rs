//! Unit formatting/parsing, port of CircuitElm.getUnitText and EditDialog.parseUnits.

pub const MU: &str = "\u{00b5}"; // µ

// Java CircuitElm SCALE_* constants (probe/output value display scale)
pub const SCALE_AUTO: i32 = 0;
pub const SCALE_1: i32 = 1;
pub const SCALE_M: i32 = 2;
pub const SCALE_MU: i32 = 3;

pub fn get_unit_text_with_scale(v: f64, u: &str, scale: i32) -> String {
    if scale == SCALE_1 {
        format!("{} {}", format(v, false), u)
    } else if scale == SCALE_M {
        format!("{} m{}", format(1e3 * v, false), u)
    } else if scale == SCALE_MU {
        format!("{} {}{}", format(1e6 * v, false), MU, u)
    } else {
        get_unit_text(v, u)
    }
}

// GWT NumberFormat "####.###" / "####.#" approximation: up to 3 (or 1) decimal
// places, no thousands separators, trailing zeroes stripped.
pub fn format(v: f64, short: bool) -> String {
    if v.is_nan() {
        return "NaN".to_string();
    }
    let places = if short { 1 } else { 3 };
    let s = format!("{:.*}", places, v);
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    if s == "-0" {
        "0".to_string()
    } else {
        s
    }
}

fn unit_text(v: f64, u: &str, short: bool) -> String {
    let sp = if short { "" } else { " " };
    let va = v.abs();
    if va < 1e-14 {
        return format!("0{}{}", sp, u);
    }
    if va < 1e-9 {
        return format!("{}{}p{}", format(v * 1e12, short), sp, u);
    }
    if va < 1e-6 {
        return format!("{}{}n{}", format(v * 1e9, short), sp, u);
    }
    if va < 1e-3 {
        return format!("{}{}{}{}", format(v * 1e6, short), sp, MU, u);
    }
    if va < 1.0 {
        return format!("{}{}m{}", format(v * 1e3, short), sp, u);
    }
    if va < 1e3 {
        return format!("{}{}{}", format(v, short), sp, u);
    }
    if va < 1e6 {
        return format!("{}{}k{}", format(v * 1e-3, short), sp, u);
    }
    if va < 1e9 {
        return format!("{}{}M{}", format(v * 1e-6, short), sp, u);
    }
    format!("{}{}G{}", format(v * 1e-9, short), sp, u)
}

pub fn get_unit_text(v: f64, u: &str) -> String {
    unit_text(v, u, false)
}

pub fn get_short_unit_text(v: f64, u: &str) -> String {
    unit_text(v, u, true)
}

pub fn get_voltage_text(v: f64) -> String {
    get_unit_text(v, "V")
}

pub fn get_voltage_d_text(v: f64) -> String {
    get_unit_text(v.abs(), "V")
}

pub fn get_current_text(i: f64) -> String {
    get_unit_text(i, "A")
}

pub fn get_current_d_text(i: f64) -> String {
    get_unit_text(i.abs(), "A")
}

pub fn get_time_text(mut v: f64) -> String {
    if v >= 60.0 {
        let h = (v / 3600.0).floor();
        v -= 3600.0 * h;
        let m = (v / 60.0).floor();
        v -= 60.0 * m;
        if h == 0.0 {
            return format!("{}:{}{}", m, if v >= 10.0 { "" } else { "0" }, format(v, false));
        }
        return format!(
            "{}:{}{}:{}{}",
            h,
            if m >= 10.0 { "" } else { "0" },
            m,
            if v >= 10.0 { "" } else { "0" },
            format(v, false)
        );
    }
    get_unit_text(v, "s")
}

// parse a string with unit multiplier suffix, like EditDialog.parseUnits.
// supports f/p/n/u/µ/m/k/M/meg/G suffixes, "2k2" shorthand, "rms" -> *sqrt(2).
pub fn parse_units(s: &str) -> Result<f64, String> {
    let mut s = s.trim().to_string();
    if s.is_empty() {
        return Err("empty".into());
    }
    let mut mult = 1.0;
    let rms = s.ends_with("rms");
    if rms {
        s = s[..s.len() - 3].trim_end().to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    // strip trailing unit words like "V", "A", "Hz", "ohms" etc: keep only the
    // numeric part plus a single multiplier char.
    // find end of numeric portion
    let mut num_end = 0;
    let mut seen_e = false;
    for (i, c) in chars.iter().enumerate() {
        if c.is_ascii_digit() || *c == '.' || *c == '-' || *c == '+' {
            num_end = i + 1;
            seen_e = false;
        } else if (*c == 'e' || *c == 'E') && i > 0 && !seen_e {
            // scientific notation
            num_end = i + 1;
            seen_e = true;
        } else {
            break;
        }
    }
    if num_end == 0 {
        return Err(format!("no digits in {}", s));
    }
    // "2k2" style: digit, multiplier, digit
    let num: String = chars[..num_end].iter().collect();
    if num_end < chars.len() {
        let rest_str: String = chars[num_end..].iter().collect();
        if rest_str.to_lowercase().starts_with("meg") {
            mult = 1e6;
        } else {
            let mc = chars[num_end];
            let m = match mc {
                'f' | 'F' => 1e-15,
                'p' | 'P' => 1e-12,
                'n' | 'N' => 1e-9,
                'u' | 'µ' => 1e-6,
                'm' => 1e-3,
                'k' | 'K' => 1e3,
                'M' => 1e6,
                'G' => 1e9,
                'c' => 1e-2,
                _ => 0.0,
            };
            if m != 0.0 {
                mult = m;
                // check for digit after multiplier ("2k2")
                let rest: String = chars[num_end + 1..].iter().collect();
                let rest = rest.trim();
                if !rest.is_empty() && rest.chars().next().unwrap().is_ascii_digit() {
                    // append fractional part
                    let frac: f64 = format!(
                        "0.{}",
                        rest.trim_end_matches(|c: char| !c.is_ascii_digit())
                    )
                    .parse()
                    .unwrap_or(0.0);
                    let v: f64 = num.parse().map_err(|_| format!("bad number {}", num))?;
                    let sign = if v < 0.0 || num.starts_with('-') { -1.0 } else { 1.0 };
                    let mut r = sign * (v.abs() + frac) * mult;
                    if rms {
                        r *= std::f64::consts::SQRT_2;
                    }
                    return Ok(r);
                }
            }
        }
    }
    let v: f64 = num.parse().map_err(|_| format!("bad number {}", num))?;
    let mut r = v * mult;
    if rms {
        r *= std::f64::consts::SQRT_2;
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse() {
        assert!((parse_units("100").unwrap() - 100.0).abs() < 1e-12);
        assert!((parse_units("1k").unwrap() - 1000.0).abs() < 1e-12);
        assert!((parse_units("2k2").unwrap() - 2200.0).abs() < 1e-12);
        assert!((parse_units("10u").unwrap() - 1e-5).abs() < 1e-15);
        assert!((parse_units("4.7meg").unwrap() - 4.7e6).abs() < 1e-3);
        assert!((parse_units("1.5nF").unwrap() - 1.5e-9).abs() < 1e-18);
        assert!((parse_units("10rms").unwrap() - 10.0 * 2f64.sqrt()).abs() < 1e-12);
        assert!((parse_units("1e-6").unwrap() - 1e-6).abs() < 1e-18);
    }

    #[test]
    fn test_format() {
        assert_eq!(get_short_unit_text(1500.0, ""), "1.5k");
        assert_eq!(get_unit_text(0.000001, "F"), "1 \u{00b5}F");
        assert_eq!(get_unit_text(0.0, "V"), "0 V");
    }
}
