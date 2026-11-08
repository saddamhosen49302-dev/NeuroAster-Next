fn main() {
    let mut acc: i64 = 0; let mut i: i64 = 0;
    while i < 10_000_000 { acc += i * 3; i += 1; }
    std::process::exit(acc as i32);
}
