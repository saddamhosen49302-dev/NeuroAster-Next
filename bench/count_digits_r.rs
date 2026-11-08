fn digits(n: i64) -> i64 {
    if n == 0 { return 1; }
    let mut x = n; let mut count: i64 = 0;
    while x > 0 { x /= 10; count += 1; }
    count
}
fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 1;
    while i < 1_000_000 { sum += digits(i); i += 1; }
    std::process::exit(sum as i32);
}
