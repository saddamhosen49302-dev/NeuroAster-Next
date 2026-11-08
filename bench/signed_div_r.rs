fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 1;
    while i < 10_000_000 { sum += 1000000 / (i + 1); i += 1; }
    std::process::exit(sum as i32);
}
