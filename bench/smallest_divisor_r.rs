fn smallest_div(n: i64) -> i64 {
    let mut d: i64 = 2;
    while d * d <= n { if n % d == 0 { return d; } d += 1; }
    n
}
fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 2;
    while i < 500_000 { sum += smallest_div(i); i += 1; }
    std::process::exit((sum % 10000) as i32);
}
