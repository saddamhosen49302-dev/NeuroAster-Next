fn binom(n: i64, k: i64) -> i64 {
    if k == 0 { return 1; }
    if k > n { return 0; }
    let mut r: i64 = 1; let mut i: i64 = 0;
    while i < k { r = r * (n - i) / (i + 1); i += 1; }
    r
}
fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 0;
    while i < 500_000 { sum += binom(20, 10); i += 1; }
    std::process::exit((sum % 10000) as i32);
}
