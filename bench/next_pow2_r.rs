fn next_pow2(n: i64) -> i64 {
    let mut p: i64 = 1;
    while p < n { p *= 2; }
    p
}
fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 1;
    while i < 5_000_000 { sum += next_pow2(i); i += 1; }
    std::process::exit((sum % 10000) as i32);
}
