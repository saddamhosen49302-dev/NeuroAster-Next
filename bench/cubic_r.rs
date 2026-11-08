fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 0;
    while i < 1_000_000 { sum += i * i * i; i += 1; }
    std::process::exit(sum as i32);
}
