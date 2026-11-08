fn main() {
    let mut total: i64 = 0; let mut i: i64 = 1;
    while i < 1_000_000 {
        let mut x = i; let mut count: i64 = 0;
        while x > 0 { if x % 2 == 1 { count += 1; } x /= 2; }
        total += count;
        i += 1;
    }
    std::process::exit(total as i32);
}
