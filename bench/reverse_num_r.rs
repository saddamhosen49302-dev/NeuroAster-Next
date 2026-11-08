fn rev(n: i64) -> i64 {
    let mut x = n; let mut r: i64 = 0;
    while x > 0 { r = r * 10 + (x % 10); x /= 10; }
    r
}
fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 1;
    while i < 1_000_000 { sum += rev(i); i += 1; }
    std::process::exit((sum % 10000) as i32);
}
