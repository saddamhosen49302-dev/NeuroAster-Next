fn main() {
    let mut i: i64 = 0; let mut count: i64 = 0;
    while i < 10_000_000 && i >= 0 && count < 10_000_000 {
        if i > 0 && i < 10_000_000 && i != 5_000_000 { count += 1; }
        i += 1;
    }
    std::process::exit(count as i32);
}
