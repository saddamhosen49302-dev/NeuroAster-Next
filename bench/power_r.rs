fn pow_int(base: i64, exp: i64) -> i64 {
    let mut result: i64 = 1; let mut i: i64 = 0;
    while i < exp { result *= base; i += 1; }
    result
}
fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 1;
    while i < 1_000_000 { sum += pow_int(i % 100, 3); i += 1; }
    std::process::exit(sum as i32);
}
