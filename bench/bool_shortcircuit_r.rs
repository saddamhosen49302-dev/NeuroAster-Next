fn main() {
    let mut count: i64 = 0;
    let mut i: i64 = 0;
    while i < 10_000_000 {
        if i > 10 && i < 1000 && i != 500 { count += 1; }
        if i == 0 || i == 500000 || i == 9999999 { count += 10; }
        i += 1;
    }
    std::process::exit(count as i32);
}
