fn main() {
    let mut total: i64 = 0; let mut i: i64 = 1;
    while i < 1_000_000 {
        let x = i; let mut count: i64 = 0;
        if x & 1 == 1 { count += 1; }
        if x & 2 == 2 { count += 1; }
        if x & 4 == 4 { count += 1; }
        if x & 8 == 8 { count += 1; }
        if x & 16 == 16 { count += 1; }
        if x & 32 == 32 { count += 1; }
        if x & 64 == 64 { count += 1; }
        if x & 128 == 128 { count += 1; }
        total += count;
        i += 1;
    }
    std::process::exit(total as i32);
}
