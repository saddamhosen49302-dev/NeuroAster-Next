fn gcd2(a: i64, b: i64) -> i64 {
    let mut x = a; let mut y = b;
    while y != 0 { let t = y; y = x % y; x = t; }
    x
}
fn lcm(a: i64, b: i64) -> i64 {
    if a == 0 || b == 0 { return 0; }
    (a / gcd2(a, b)) * b
}
fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 1;
    while i < 1_000_000 { sum += lcm(i % 100, i % 50 + 1); i += 1; }
    std::process::exit((sum % 10000) as i32);
}
