fn main() {
    let mut i: i64 = 0;
    while i < 100_000_000 { i += 1; }
    std::process::exit(i as i32);
}
