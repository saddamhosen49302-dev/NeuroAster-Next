fn main() {
    let mut a: i64 = 12345;
    let mut b: i64 = 67890;
    let mut i: i64 = 0;
    while i < 5_000_000 { a ^= b; b ^= a; a ^= b; i += 1; }
    std::process::exit((a + b) as i32);
}
