fn clamp(x: i64, lo: i64, hi: i64) -> i64 {
    if x < lo { return lo; }
    if x > hi { return hi; }
    x
}
fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 0;
    while i < 5_000_000 { sum += clamp(i % 200 - 100, 0, 50); i += 1; }
    std::process::exit(sum as i32);
}
