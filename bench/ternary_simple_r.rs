fn main() {
    let mut sum: i64 = 0;
    let mut i: i64 = 0;
    while i < 5_000_000 {
        let v = if i > 1000 { 100 } else { 200 };
        sum += v;
        i += 1;
    }
    std::process::exit(sum as i32);
}
