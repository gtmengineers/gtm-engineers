//! JavaScript's own rules, where a tool's output depends on them: `String(v)`, numbers as JavaScript writes them,
//! `toLocaleString("en-US")`, `toFixed`, `Number(v)`, `Math.round`, `trim()`, UTF-16 `slice`, and `new Date(text)`
//! (V8's parser: ES5 ISO forms, then its legacy forms) with `toISOString()`. Local time is UTC (production's zone).
use serde_json::Value;

/// JavaScript's white space and line terminators (`\s`, `trim()`).
pub fn is_ws(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}
/// The same set as a regex class body (`[{WS}]`).
pub const WS: &str = "\t\n\u{b}\u{c}\r \u{a0}\u{1680}\u{2000}-\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}";

pub fn trim(s: &str) -> &str {
    s.trim_matches(is_ws)
}

/// `s.slice(0, n)` in UTF-16 code units (a pair cut in half is dropped).
pub fn slice(s: &str, n: usize) -> String {
    let mut used = 0;
    let mut out = String::new();
    for c in s.chars() {
        used += c.len_utf16();
        if used > n {
            break;
        }
        out.push(c);
    }
    out
}

/// `String(n)` for a number.
pub fn num_str(n: f64) -> String {
    if n.is_nan() {
        return "NaN".into();
    }
    if n.is_infinite() {
        return if n > 0. { "Infinity" } else { "-Infinity" }.into();
    }
    if n == 0. {
        return "0".into();
    }
    let a = n.abs();
    if (1e-6..1e21).contains(&a) {
        return format!("{n}");
    }
    let e = format!("{n:e}");
    match e.split_once('e') {
        Some((m, x)) if x.starts_with('-') => format!("{m}e{x}"),
        Some((m, x)) => format!("{m}e+{x}"),
        None => e,
    }
}

/// `String(v)`.
pub fn string(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => num_str(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => s.clone(),
        Value::Array(a) => a
            .iter()
            .map(|x| {
                if x.is_null() {
                    String::new()
                } else {
                    string(x)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

/// `${v}` in a template, where a missing value reads "undefined".
pub fn tpl(v: &Value) -> String {
    if v.is_null() {
        "undefined".into()
    } else {
        string(v)
    }
}

pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0. && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// `a === b` for values read from JSON (objects are never the same object).
pub fn strict_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(_) | Value::Object(_), _) | (_, Value::Array(_) | Value::Object(_)) => false,
        _ => a == b,
    }
}

/// `Number(v)`.
pub fn to_number(v: &Value) -> f64 {
    match v {
        Value::Null => 0.,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) => str_number(s),
        Value::Array(a) if a.is_empty() => 0.,
        Value::Array(a) if a.len() == 1 => str_number(&string(&a[0])),
        _ => f64::NAN,
    }
}
fn str_number(s: &str) -> f64 {
    let t = trim(s);
    if t.is_empty() {
        return 0.;
    }
    for (p, radix) in [
        ("0x", 16),
        ("0X", 16),
        ("0o", 8),
        ("0O", 8),
        ("0b", 2),
        ("0B", 2),
    ] {
        if let Some(d) = t.strip_prefix(p) {
            return u128::from_str_radix(d, radix).map_or(f64::NAN, |n| n as f64);
        }
    }
    let body = t.strip_prefix(['+', '-']).unwrap_or(t);
    if body == "Infinity" {
        return if t.starts_with('-') {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    let mut digits = false;
    let mut chars = body.chars().peekable();
    while chars.peek().is_some_and(char::is_ascii_digit) {
        chars.next();
        digits = true;
    }
    if chars.peek() == Some(&'.') {
        chars.next();
        while chars.peek().is_some_and(char::is_ascii_digit) {
            chars.next();
            digits = true;
        }
    }
    if !digits {
        return f64::NAN;
    }
    if matches!(chars.peek(), Some('e' | 'E')) {
        chars.next();
        if matches!(chars.peek(), Some('+' | '-')) {
            chars.next();
        }
        let mut exp = false;
        while chars.peek().is_some_and(char::is_ascii_digit) {
            chars.next();
            exp = true;
        }
        if !exp {
            return f64::NAN;
        }
    }
    if chars.next().is_some() {
        return f64::NAN;
    }
    t.parse().unwrap_or(f64::NAN)
}

/// `Math.round(x)`.
pub fn round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let f = x.floor();
    if x - f >= 0.5 { f + 1. } else { f }
}

/// A number as JSON writes it: whole numbers without `.0`, NaN and infinities as null.
pub fn jnum(x: f64) -> Value {
    if !x.is_finite() {
        Value::Null
    } else if x.fract() == 0. && x.abs() < 9_007_199_254_740_992. {
        Value::from(x as i64)
    } else {
        Value::from(x)
    }
}

/// The shortest decimal digits of |x| and the power of ten of the first digit (x = 0.d1d2… × 10^(e+1)).
fn digits(x: f64) -> (Vec<u8>, i32) {
    let e = format!("{:e}", x.abs());
    let (m, ex) = e.split_once('e').unwrap_or((&e, "0"));
    (
        m.bytes()
            .filter(u8::is_ascii_digit)
            .map(|b| b - b'0')
            .collect(),
        ex.parse().unwrap_or(0),
    )
}

/// Round a decimal digit string (integer part, fraction part) to `places` fraction digits, half away from zero.
fn round_digits(int: &mut Vec<u8>, frac: &mut Vec<u8>, places: usize) {
    if frac.len() <= places {
        return;
    }
    let up = frac[places] >= 5;
    frac.truncate(places);
    if up {
        let mut i = frac.len();
        loop {
            if i == 0 {
                let mut j = int.len();
                loop {
                    if j == 0 {
                        int.insert(0, 1);
                        break;
                    }
                    j -= 1;
                    if int[j] == 9 {
                        int[j] = 0;
                    } else {
                        int[j] += 1;
                        break;
                    }
                }
                break;
            }
            i -= 1;
            if frac[i] == 9 {
                frac[i] = 0;
            } else {
                frac[i] += 1;
                break;
            }
        }
    }
}
fn split_digits(d: &[u8], e: i32) -> (Vec<u8>, Vec<u8>) {
    if e >= 0 {
        let n = e as usize + 1;
        let mut int: Vec<u8> = d.iter().copied().take(n).collect();
        while int.len() < n {
            int.push(0);
        }
        (int, d.iter().copied().skip(n).collect())
    } else {
        let mut frac = vec![0; (-e - 1) as usize];
        frac.extend_from_slice(d);
        (vec![0], frac)
    }
}

/// `n.toLocaleString("en-US")`: thousands commas, at most three decimals.
pub fn locale(n: f64) -> String {
    if n.is_nan() {
        return "NaN".into();
    }
    if n.is_infinite() {
        return if n > 0. { "∞" } else { "-∞" }.into();
    }
    let (d, e) = if n == 0. { (vec![0], 0) } else { digits(n) };
    let (mut int, mut frac) = split_digits(&d, e);
    round_digits(&mut int, &mut frac, 3);
    while frac.last() == Some(&0) {
        frac.pop();
    }
    while int.len() > 1 && int[0] == 0 {
        int.remove(0);
    }
    let int: String = int.iter().map(|d| char::from(b'0' + d)).collect();
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if !frac.is_empty() {
        out.push('.');
        out.extend(frac.iter().map(|d| char::from(b'0' + d)));
    }
    if n.is_sign_negative() {
        format!("-{out}")
    } else {
        out
    }
}

/// `x.toFixed(places)` (the exact value, ties up).
pub fn to_fixed(x: f64, places: usize) -> String {
    let exact = format!("{:.80}", x.abs());
    let (i, f) = exact.split_once('.').unwrap_or((&exact, ""));
    let mut int: Vec<u8> = i.bytes().map(|b| b - b'0').collect();
    let mut frac: Vec<u8> = f.bytes().map(|b| b - b'0').collect();
    round_digits(&mut int, &mut frac, places);
    let mut out: String = int.iter().map(|d| char::from(b'0' + d)).collect();
    if places > 0 {
        out.push('.');
        out.extend(frac.iter().map(|d| char::from(b'0' + d)));
    }
    let zero = int.iter().all(|d| *d == 0) && frac.iter().all(|d| *d == 0);
    if x < 0. && !zero {
        format!("-{out}")
    } else {
        out
    }
}

// ---- dates ----------------------------------------------------------------------------------------------------------
const MAX_TIME: f64 = 8.64e15;

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// `new Date(ms).toISOString()`; None where JavaScript throws (an invalid time).
pub fn iso(ms: f64) -> Option<String> {
    if !ms.is_finite() || ms.abs() > MAX_TIME {
        return None;
    }
    let ms = ms.trunc() as i64;
    let day = ms.div_euclid(86_400_000);
    let rest = ms.rem_euclid(86_400_000);
    let (y, m, d) = civil_from_days(day);
    let year = if (0..=9999).contains(&y) {
        format!("{y:04}")
    } else if y < 0 {
        format!("-{:06}", -y)
    } else {
        format!("+{y:06}")
    };
    Some(format!(
        "{year}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z",
        rest / 3_600_000,
        rest / 60_000 % 60,
        rest / 1000 % 60,
        rest % 1000
    ))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kw {
    Invalid,
    Month(i64),
    Zone(i64),
    TimeSep,
    AmPm(i64),
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Tok {
    Num { n: i64, len: usize },
    Sym(char),
    Space,
    Word { kw: Kw, len: usize },
    Unknown,
    End,
}
impl Tok {
    fn fixed(&self, l: usize) -> Option<i64> {
        match *self {
            Tok::Num { n, len } if len == l => Some(n),
            _ => None,
        }
    }
    fn sign(&self) -> Option<i64> {
        match self {
            Tok::Sym('+') => Some(1),
            Tok::Sym('-') => Some(-1),
            _ => None,
        }
    }
    fn is_z(&self) -> bool {
        matches!(
            self,
            Tok::Word {
                kw: Kw::Zone(0),
                len: 1
            }
        )
    }
}
fn keyword(w: &[char], len: usize) -> Kw {
    let mut p = [0u32; 3];
    for (i, c) in w.iter().take(3).enumerate() {
        p[i] = u32::from(*c) | 0x20;
    }
    const MONTHS: [&str; 12] = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let table: [(&str, Kw); 16] = [
        ("am", Kw::AmPm(0)),
        ("pm", Kw::AmPm(12)),
        ("ut", Kw::Zone(0)),
        ("utc", Kw::Zone(0)),
        ("z", Kw::Zone(0)),
        ("gmt", Kw::Zone(0)),
        ("cdt", Kw::Zone(-5)),
        ("cst", Kw::Zone(-6)),
        ("edt", Kw::Zone(-4)),
        ("est", Kw::Zone(-5)),
        ("mdt", Kw::Zone(-6)),
        ("mst", Kw::Zone(-7)),
        ("pdt", Kw::Zone(-7)),
        ("pst", Kw::Zone(-8)),
        ("t", Kw::TimeSep),
        ("", Kw::Invalid),
    ];
    let key = |s: &str| {
        let mut k = [0u32; 3];
        for (i, c) in s.chars().enumerate() {
            k[i] = u32::from(c);
        }
        k
    };
    for (i, m) in MONTHS.iter().enumerate() {
        if key(m) == p {
            return Kw::Month(i as i64 + 1);
        }
    }
    for (s, kw) in table {
        if !s.is_empty() && key(s) == p && len <= 3 {
            return kw;
        }
    }
    Kw::Invalid
}

struct Scanner {
    s: Vec<char>,
    i: usize,
    next: Tok,
}
impl Scanner {
    fn new(t: &str) -> Self {
        let mut s = Scanner {
            s: t.chars().collect(),
            i: 0,
            next: Tok::End,
        };
        s.next = s.scan();
        s
    }
    fn ch(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }
    fn scan(&mut self) -> Tok {
        let Some(c) = self.ch() else { return Tok::End };
        if c.is_ascii_digit() {
            let (mut n, mut len) = (0i64, 0usize);
            while let Some(d) = self.ch().filter(char::is_ascii_digit) {
                if len < 9 {
                    n = n * 10 + i64::from(d as u8 - b'0');
                }
                len += 1;
                self.i += 1;
            }
            return Tok::Num { n, len };
        }
        if matches!(c, ':' | '-' | '+' | '.' | ')') {
            self.i += 1;
            return Tok::Sym(c);
        }
        if c >= 'A' && !is_ws(c) {
            let mut w = vec![];
            while let Some(d) = self.ch().filter(|d| *d >= 'A' && !is_ws(*d)) {
                w.push(d);
                self.i += 1;
            }
            return Tok::Word {
                kw: keyword(&w, w.len()),
                len: w.len(),
            };
        }
        if is_ws(c) {
            while self.ch().is_some_and(is_ws) {
                self.i += 1;
            }
            return Tok::Space;
        }
        if c == '(' {
            let mut balance = 0;
            loop {
                match self.ch() {
                    Some(')') => balance -= 1,
                    Some('(') => balance += 1,
                    _ => {}
                }
                self.i += 1;
                if balance <= 0 || self.ch().is_none() {
                    break;
                }
            }
            return Tok::Unknown;
        }
        self.i += 1;
        Tok::Unknown
    }
    fn peek(&self) -> Tok {
        self.next
    }
    fn take(&mut self) -> Tok {
        let t = self.next;
        self.next = self.scan();
        t
    }
    fn skip(&mut self, c: char) -> bool {
        if self.next == Tok::Sym(c) {
            self.take();
            true
        } else {
            false
        }
    }
}

const NONE: i64 = i64::MIN;
#[derive(Default)]
struct Day {
    comp: Vec<i64>,
    named_month: Option<i64>,
    iso: bool,
}
impl Day {
    fn add(&mut self, n: i64) -> bool {
        if self.comp.len() < 3 {
            self.comp.push(n);
            true
        } else {
            false
        }
    }
    fn write(mut self) -> Option<(i64, i64, i64)> {
        if self.comp.is_empty() {
            return None;
        }
        while self.comp.len() < 3 {
            self.comp.push(1);
        }
        let is_day = |x: i64| (1..=31).contains(&x);
        let c = &self.comp;
        let (mut year, month, day) = match self.named_month {
            None if self.iso || !is_day(c[0]) => (c[0], c[1], c[2]),
            None => (c[2], c[0], c[1]),
            Some(m) if !is_day(c[0]) => (c[0], m, c[1]),
            Some(m) => (c[1], m, c[0]),
        };
        if !self.iso {
            if (0..=49).contains(&year) {
                year += 2000;
            } else if (50..=99).contains(&year) {
                year += 1900;
            }
        }
        ((1..=12).contains(&month) && is_day(day)).then_some((year, month, day))
    }
}
#[derive(Default)]
struct Time {
    comp: Vec<i64>,
    hour_offset: Option<i64>,
}
impl Time {
    fn empty(&self) -> bool {
        self.comp.is_empty()
    }
    fn expecting(&self, n: i64) -> bool {
        match self.comp.len() {
            1 | 2 => (0..=59).contains(&n),
            3 => (0..=999).contains(&n),
            _ => false,
        }
    }
    fn add(&mut self, n: i64) -> bool {
        if self.comp.len() < 4 {
            self.comp.push(n);
            true
        } else {
            false
        }
    }
    fn add_final(&mut self, n: i64) -> bool {
        if !self.add(n) {
            return false;
        }
        while self.comp.len() < 4 {
            self.comp.push(0);
        }
        true
    }
    fn write(mut self) -> Option<i64> {
        while self.comp.len() < 4 {
            self.comp.push(0);
        }
        let (mut h, m, s, ms) = (self.comp[0], self.comp[1], self.comp[2], self.comp[3]);
        if let Some(off) = self.hour_offset {
            if !(0..=12).contains(&h) {
                return None;
            }
            h = h % 12 + off;
        }
        let ok = (0..=23).contains(&h)
            && (0..=59).contains(&m)
            && (0..=59).contains(&s)
            && (0..=999).contains(&ms);
        if !ok && (h != 24 || m != 0 || s != 0 || ms != 0) {
            return None;
        }
        Some(((h * 60 + m) * 60 + s) * 1000 + ms)
    }
}
struct Zone {
    sign: i64,
    hour: i64,
    minute: i64,
}
impl Default for Zone {
    fn default() -> Self {
        Zone {
            sign: NONE,
            hour: NONE,
            minute: NONE,
        }
    }
}
impl Zone {
    fn set(&mut self, hours: i64) {
        self.sign = if hours < 0 { -1 } else { 1 };
        self.hour = hours.abs();
        self.minute = 0;
    }
    fn expecting(&self, n: i64) -> bool {
        self.hour != NONE && self.minute == NONE && (0..=59).contains(&n)
    }
    fn is_utc(&self) -> bool {
        self.hour == 0 && self.minute == 0
    }
    fn empty(&self) -> bool {
        self.sign == NONE
    }
    /// Seconds east of UTC; None = local time (UTC here).
    fn write(self) -> Option<Option<i64>> {
        if self.sign == NONE {
            return Some(None);
        }
        let h = if self.hour == NONE { 0 } else { self.hour };
        let m = if self.minute == NONE { 0 } else { self.minute };
        let total = h * 3600 + m * 60;
        if total > 1_073_741_823 {
            return None;
        }
        Some(Some(if self.sign < 0 { -total } else { total }))
    }
}

fn read_ms(n: i64, len: usize) -> i64 {
    match len {
        1 => n * 100,
        2 => n * 10,
        3 => n,
        _ => n / 10i64.pow(len.min(9) as u32 - 3),
    }
}

/// The ES5 form; Err(()) = invalid, Ok(token) = the first token it didn't handle (End when it handled all).
fn es5(sc: &mut Scanner, day: &mut Day, time: &mut Time, tz: &mut Zone) -> Result<Tok, ()> {
    if let Some(sign) = sc.peek().sign() {
        let sign_tok = sc.take();
        let Some(y) = sc.peek().fixed(6) else {
            return Ok(sign_tok);
        };
        if sign < 0 && y == 0 {
            return Ok(sign_tok);
        }
        sc.take();
        day.add(sign * y);
    } else if let Some(y) = sc.peek().fixed(4) {
        sc.take();
        day.add(y);
    } else {
        return Ok(sc.take());
    }
    if sc.skip('-') {
        match sc.peek().fixed(2) {
            Some(m) if (1..=12).contains(&m) => {
                sc.take();
                day.add(m);
            }
            _ => return Ok(sc.take()),
        }
        if sc.skip('-') {
            match sc.peek().fixed(2) {
                Some(d) if (1..=31).contains(&d) => {
                    sc.take();
                    day.add(d);
                }
                _ => return Ok(sc.take()),
            }
        }
    }
    if !matches!(
        sc.peek(),
        Tok::Word {
            kw: Kw::TimeSep,
            ..
        }
    ) {
        if sc.peek() != Tok::End {
            return Ok(sc.take());
        }
    } else {
        sc.take();
        let h = sc
            .peek()
            .fixed(2)
            .filter(|h| (0..=24).contains(h))
            .ok_or(())?;
        let h24 = h == 24;
        sc.take();
        time.add(h);
        if !sc.skip(':') {
            return Err(());
        }
        let m = sc
            .peek()
            .fixed(2)
            .filter(|m| (0..=59).contains(m) && !(h24 && *m > 0))
            .ok_or(())?;
        sc.take();
        time.add(m);
        if sc.skip(':') {
            let s = sc
                .peek()
                .fixed(2)
                .filter(|s| (0..=59).contains(s) && !(h24 && *s > 0))
                .ok_or(())?;
            sc.take();
            time.add(s);
            if sc.skip('.') {
                let Tok::Num { n, len } = sc.peek() else {
                    return Err(());
                };
                if h24 && n > 0 {
                    return Err(());
                }
                sc.take();
                time.add(read_ms(n, len));
            }
        }
        if sc.peek().is_z() {
            sc.take();
            tz.set(0);
        } else if let Some(sign) = sc.peek().sign() {
            sc.take();
            tz.sign = sign;
            if let Some(hm) = sc.peek().fixed(4) {
                sc.take();
                let (hh, mm) = (hm / 100, hm % 100);
                if !(0..=23).contains(&hh) || !(0..=59).contains(&mm) {
                    return Err(());
                }
                tz.hour = hh;
                tz.minute = mm;
            } else {
                let hh = sc
                    .peek()
                    .fixed(2)
                    .filter(|h| (0..=23).contains(h))
                    .ok_or(())?;
                sc.take();
                tz.hour = hh;
                if !sc.skip(':') {
                    return Err(());
                }
                let mm = sc
                    .peek()
                    .fixed(2)
                    .filter(|m| (0..=59).contains(m))
                    .ok_or(())?;
                sc.take();
                tz.minute = mm;
            }
        }
        if sc.peek() != Tok::End {
            return Err(());
        }
    }
    if tz.empty() && time.empty() {
        tz.set(0);
    }
    day.iso = true;
    Ok(Tok::End)
}

/// `new Date(text).getTime()`; None = an invalid date.
pub fn parse_date(text: &str) -> Option<f64> {
    let mut sc = Scanner::new(text);
    let (mut day, mut time, mut tz) = (Day::default(), Time::default(), Zone::default());
    let mut tok = es5(&mut sc, &mut day, &mut time, &mut tz).ok()?;
    let mut has_number = !day.comp.is_empty();
    while tok != Tok::End {
        match tok {
            Tok::Num { n, .. } => {
                has_number = true;
                if sc.skip(':') {
                    if sc.skip(':') {
                        if !time.empty() {
                            return None;
                        }
                        time.add(n);
                        time.add(0);
                    } else {
                        if !time.add(n) {
                            return None;
                        }
                        if sc.peek() == Tok::Sym('.') {
                            sc.take();
                        }
                    }
                } else if sc.peek() == Tok::Sym('.') && time.expecting(n) {
                    sc.take();
                    time.add(n);
                    let Tok::Num { n: m, len: ml } = sc.peek() else {
                        return None;
                    };
                    sc.take();
                    time.add_final(read_ms(m, ml));
                } else if tz.expecting(n) {
                    tz.minute = n;
                } else if time.expecting(n) {
                    time.add_final(n);
                    let p = sc.peek();
                    if !(p == Tok::End || p == Tok::Space || p.is_z() || p.sign().is_some()) {
                        return None;
                    }
                } else {
                    if !day.add(n) {
                        return None;
                    }
                    sc.skip('-');
                }
            }
            Tok::Word { kw, .. } => match kw {
                Kw::AmPm(off) if !time.empty() => time.hour_offset = Some(off),
                Kw::Month(m) => {
                    day.named_month = Some(m);
                    sc.skip('-');
                }
                Kw::Zone(h) if has_number => tz.set(h),
                _ => {
                    if has_number || matches!(sc.peek(), Tok::Num { .. }) {
                        return None;
                    }
                }
            },
            Tok::Sym(c) if (c == '+' || c == '-') && (tz.is_utc() || !time.empty()) => {
                tz.sign = if c == '+' { 1 } else { -1 };
                let (mut n, mut len) = (0, 0);
                if let Tok::Num { n: x, len: l } = sc.peek() {
                    sc.take();
                    n = x;
                    len = l;
                }
                has_number = true;
                if sc.peek() == Tok::Sym(':') {
                    tz.hour = n;
                    tz.minute = NONE;
                } else if len == 1 || len == 2 {
                    tz.hour = n;
                    tz.minute = 0;
                } else if len == 3 || len == 4 {
                    tz.hour = n / 100;
                    tz.minute = n % 100;
                } else {
                    return None;
                }
            }
            Tok::Sym(c) if (c == '+' || c == '-' || c == ')') && has_number => return None,
            _ => {}
        }
        tok = sc.take();
    }
    let (y, m, d) = day.write()?;
    let ms = time.write()?;
    let offset = tz.write()?;
    let days = days_from_civil(y, m, 1) + d - 1;
    let mut t = days as f64 * 86_400_000. + ms as f64;
    if let Some(off) = offset {
        t -= off as f64 * 1000.;
    }
    (t.abs() <= MAX_TIME).then_some(t)
}

/// Serialize a number as JSON from JavaScript would (whole numbers without `.0`).
pub fn ser_num<S: serde::Serializer>(v: &f64, s: S) -> Result<S::Ok, S::Error> {
    serde::Serialize::serialize(&jnum(*v), s)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers() {
        assert_eq!(num_str(1e21), "1e+21");
        assert_eq!(num_str(2.5e-7), "2.5e-7");
        assert_eq!(num_str(0.000001), "0.000001");
        assert_eq!(locale(1234567.891), "1,234,567.891");
        assert_eq!(locale(999.9995), "1,000");
        assert_eq!(locale(0.0005), "0.001");
        assert_eq!(to_fixed(1.25, 1), "1.3");
        assert_eq!(to_fixed(4.3, 2), "4.30");
    }
    #[test]
    fn dates() {
        let d = |s: &str| parse_date(s).and_then(iso).map(|x| x[..10].to_string());
        assert_eq!(
            d("2024-01-05T10:00:00.123+05:30").as_deref(),
            Some("2024-01-05")
        );
        assert_eq!(d(" 2024-02-30 ").as_deref(), Some("2024-03-01"));
        assert_eq!(d("Jan 5, 2024").as_deref(), Some("2024-01-05"));
        assert_eq!(d("2 days ago"), None);
        assert_eq!(d("2024-13-45"), None);
    }
}
