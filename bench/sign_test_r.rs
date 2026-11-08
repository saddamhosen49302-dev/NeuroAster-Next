fn sign(x: i64) -> i64 {
    if x > 0 { return 1; }
    if x < 0 { return -1; }
    0
}
fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 0;
    while i < 5_000_000 { sum += sign(i % 200 - 100); i += 1; }
    std::process::exit(sum as i32);
}
