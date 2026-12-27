pub const CENT: f64 = 0.01;
pub fn money(usd: f64, per: Option<&str>) -> String {
    let suffix = per
        .filter(|s| !s.is_empty())
        .map_or_else(String::new, |s| format!("/{s}"));
    if !usd.is_finite() || usd == 0.0 {
        return format!("$0{suffix}");
    }
    let a = usd.abs();
    let sign = if usd < 0.0 { "−" } else { "" };
    let s = if a >= 1.0 {
        let digits = if a.fract() == 0.0 { 0 } else { 2 };
        // Intl rounds decimal ties away from zero; its decimal input is the shortest JS representation.
        let raw = intl_decimal(a, digits);
        let mut parts = raw.split('.');
        let whole = parts.next().unwrap_or("");
        let mut grouped = String::new();
        for (i, c) in whole.chars().enumerate() {
            if i > 0 && (whole.len() - i).is_multiple_of(3) {
                grouped.push(',')
            }
            grouped.push(c)
        }
        if let Some(f) = parts.next() {
            grouped.push('.');
            grouped.push_str(f)
        }
        grouped
    } else if a >= 0.1 {
        fixed(a, 2)
    } else {
        let digits = (1.0 - a.log10().floor()).clamp(2.0, 6.0) as usize;
        let mut s = fixed(a, digits);
        if s.contains('.') && s.chars().any(|c| ('1'..='9').contains(&c)) {
            while s.ends_with('0') {
                s.pop();
            }
        }
        if s.parse::<f64>().unwrap_or(0.0) == 0.0 {
            "0.000001".into()
        } else {
            s
        }
    };
    format!("{sign}${s}{suffix}")
}
// Intl formats the shortest decimal representation, unlike Number.toFixed,
// which rounds the exact binary value. Keep these two paths separate.
fn intl_decimal(n: f64, digits: usize) -> String {
    let raw = n.to_string();
    let (whole, fraction) = raw.split_once('.').unwrap_or((&raw, ""));
    let mut all = format!(
        "{whole}{}",
        fraction.chars().take(digits).collect::<String>()
    );
    for _ in fraction.len()..digits {
        all.push('0');
    }
    if fraction.as_bytes().get(digits).is_some_and(|b| *b >= b'5') {
        let mut bytes = all.into_bytes();
        let mut carry = true;
        for b in bytes.iter_mut().rev() {
            if *b == b'9' {
                *b = b'0';
            } else {
                *b += 1;
                carry = false;
                break;
            }
        }
        if carry {
            bytes.insert(0, b'1');
        }
        all = String::from_utf8(bytes).expect("decimal digits");
    }
    if digits > 0 {
        all.insert(all.len() - digits, '.');
    }
    all
}
fn fixed(n: f64, digits: usize) -> String {
    let bits = n.to_bits();
    let exponent = ((bits >> 52) & 2047) as i32;
    let mantissa = if exponent == 0 {
        bits & ((1_u64 << 52) - 1)
    } else {
        (bits & ((1_u64 << 52) - 1)) | (1_u64 << 52)
    };
    let shift = 1075 - exponent;
    let numerator = u128::from(mantissa) * 10_u128.pow(digits as u32);
    let rounded = if shift >= 128 {
        0
    } else {
        let shift = shift as u32;
        let denominator = 1_u128 << shift;
        numerator / denominator + u128::from(numerator % denominator >= denominator / 2)
    };
    let scale = 10_u128.pow(digits as u32);
    format!("{}.{:0digits$}", rounded / scale, rounded % scale)
}
pub fn cents(c: f64, per: Option<&str>) -> String {
    money(c * CENT, per)
}
pub fn about(c: f64, per: Option<&str>) -> String {
    if c > 0.0 {
        format!("about {}", cents(c, per))
    } else {
        "free".into()
    }
}
