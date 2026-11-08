fn sum_digits(n: i64) -> i64 {
    let mut x = n; let mut s: i64 = 0;
    while x > 0 { s += x % 10; x /= 10; }
    s
}
fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 1;
    while i < 1_000_000 { sum += sum_digits(i); i += 1; }
    std::process::exit(sum as i32);
}
