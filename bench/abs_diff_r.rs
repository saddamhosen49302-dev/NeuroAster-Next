fn main() {
    let mut sum: i64 = 0; let mut i: i64 = 0;
    while i < 10_000_000 {
        let a: i64 = i;
        let b: i64 = 5_000_000;
        let diff = if a > b { a - b } else { b - a };
        sum += diff;
        i += 1;
    }
    std::process::exit(sum as i32);
}
