fn min2(a: i64, b: i64) -> i64 { if a < b { a } else { b } }
fn min3(a: i64, b: i64, c: i64) -> i64 {
    let m = min2(a, b);
    min2(m, c)
}
fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 0;
    while i < 5_000_000 { sum += min3(i % 100, i % 50, i % 30); i += 1; }
    std::process::exit(sum as i32);
}
