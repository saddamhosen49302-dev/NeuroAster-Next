fn main() {
    let mut sum: i64 = 0;
    let mut i: i64 = 0;
    while i < 5_000_000 { sum += 123 + 456 * 789 - 1000; i += 1; }
    std::process::exit(sum as i32);
}
