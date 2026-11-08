fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 0;
    while i < 5_000_000 {
        let a: i64 = i; let b: i64 = i + 1;
        sum += a * b;
        i += 1;
    }
    std::process::exit(sum as i32);
}
