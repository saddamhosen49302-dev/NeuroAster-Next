fn is_pow2(n: i64) -> i64 {
    let mut x = n;
    if x <= 0 { return 0; }
    while x > 1 {
        if x % 2 != 0 { return 0; }
        x /= 2;
    }
    1
}
fn main() {
    let mut count: i64 = 0; let mut i: i64 = 1;
    while i < 10_000_000 { count += is_pow2(i); i += 1; }
    std::process::exit(count as i32);
}
