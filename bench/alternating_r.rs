fn main() {
    let mut sum: i64 = 0; let mut sign: i64 = 1; let mut i: i64 = 0;
    while i < 10_000_000 { sum += i * sign; sign = -sign; i += 1; }
    std::process::exit(sum as i32);
}
