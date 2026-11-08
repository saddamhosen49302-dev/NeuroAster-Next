fn main() {
    let mut x: i64 = 65535;
    let mut i: i64 = 0;
    while i < 10_000_000 {
        x &= 255;
        x |= 255;
        x ^= 12345;
        i += 1;
    }
    std::process::exit(x as i32);
}
