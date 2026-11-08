fn max2(a: i64, b: i64) -> i64 { if a > b { a } else { b } }
fn max3(a: i64, b: i64, c: i64) -> i64 {
    let m = max2(a, b);
    max2(m, c)
}
fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 0;
    while i < 5_000_000 { sum += max3(i % 100, i % 50, i % 30); i += 1; }
    std::process::exit(sum as i32);
}
