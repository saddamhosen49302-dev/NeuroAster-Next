fn classify(x: i64) -> i64 {
    if x < 0 { return 1; }
    if x == 0 { return 2; }
    if x < 10 { return 3; }
    if x < 100 { return 4; }
    if x < 1000 { return 5; }
    6
}
fn main() {
    let mut sum: i64 = 0;
    let mut i: i64 = 0;
    while i < 5_000_000 { sum += classify(i % 5000); i += 1; }
    std::process::exit(sum as i32);
}
