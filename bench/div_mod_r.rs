fn main() {
    let mut sum: i64 = 0;
    let mut i: i64 = 1;
    while i < 5_000_000 {
        sum += i / 7;
        sum += i % 7;
        i += 1;
    }
    std::process::exit(sum as i32);
}
