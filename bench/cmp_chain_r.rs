fn main() {
    let mut count: i64 = 0;
    let mut i: i64 = 0;
    while i < 10_000_000 {
        if i > 100 { count += 1; }
        if i < 50000 { count += 1; }
        if i == 12345 { count += 1; }
        if i >= 9000 { count += 1; }
        i += 1;
    }
    std::process::exit(count as i32);
}
