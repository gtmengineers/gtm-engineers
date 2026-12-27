/// Randomness is supplied by the caller. Mirrors Math.random().toString(36).slice(2,10).
/// Zero produces an empty id; ordinary samples produce up to eight base-36 digits.
pub fn uid(random: f64) -> String {
    assert!(
        (0.0..1.0).contains(&random),
        "random sample must be in [0, 1)"
    );
    let mut n = random;
    let mut s = String::new();
    for _ in 0..8 {
        if n == 0.0 {
            break;
        }
        n *= 36.0;
        let digit = n.floor() as u8;
        s.push(if digit < 10 {
            (b'0' + digit) as char
        } else {
            (b'a' + digit - 10) as char
        });
        n = n.fract();
    }
    s
}
