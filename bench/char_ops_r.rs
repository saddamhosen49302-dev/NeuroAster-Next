fn main() {
    let mut count: i64 = 0;
    let mut i: i64 = 0;
    while i < 10_000_000 {
        let c = 'a';
        if c == 'a' { count += 1; }
        if c != 'z' { count += 1; }
        i += 1;
    }
    std::process::exit(count as i32);
}
