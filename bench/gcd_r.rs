fn gcd(a: i64, b: i64) -> i64 {
    let mut x = a; let mut y = b;
    while y != 0 { let t = y; y = x % y; x = t; }
    x
}
fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 1;
    while i < 1_000_000 { sum += gcd(i, 12345); i += 1; }
    std::process::exit(sum as i32);
}
