fn main() {
    let mut x: i64 = 12345;
    let mut i: i64 = 0;
    while i < 10_000_000 {
        x = (x << 3) ^ (x >> 2);
        x = x | 0xABCD;
        x = x & 0xFFFF;
        i += 1;
    }
    std::process::exit(x as i32);
}
