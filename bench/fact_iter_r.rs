fn fact(n: i64) -> i64 {
    let mut r: i64 = 1; let mut i: i64 = 1;
    while i <= n { r *= i; i += 1; }
    r
}
fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 1;
    while i < 500_000 { sum += fact(10) % 1000; i += 1; }
    std::process::exit(sum as i32);
}
