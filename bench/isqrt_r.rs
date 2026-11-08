fn isqrt(n: i64) -> i64 {
    let mut x: i64 = 0;
    while (x + 1) * (x + 1) <= n { x += 1; }
    x
}
fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 1;
    while i < 500_000 { sum += isqrt(i * 17); i += 1; }
    std::process::exit(sum as i32);
}
