fn sqrt_int(n: i64) -> i64 {
    if n == 0 { return 0; }
    let mut x = n; let mut prev: i64 = 0; let mut guard = 0;
    while x != prev {
        prev = x;
        x = (x + n / x) / 2;
        guard += 1;
        if guard > 100 { return x; }
    }
    x
}
fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 1;
    while i < 100_000 { sum += sqrt_int(i * 100); i += 1; }
    std::process::exit(sum as i32);
}
