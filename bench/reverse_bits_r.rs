fn main() {
    let mut total: i64 = 0; let mut i: i64 = 1;
    while i < 100_000 {
        let mut x = i; let mut rev: i64 = 0;
        while x > 0 { rev = rev * 2 + (x % 2); x /= 2; }
        total += rev;
        i += 1;
    }
    std::process::exit(total as i32);
}
