fn main() {
    let mut a: i64 = 0; let mut b: i64 = 0; let mut c: i64 = 0;
    let mut d: i64 = 0; let mut e: i64 = 0;
    let mut i: i64 = 0;
    while i < 5_000_000 {
        a += 1; b += 2; c += 3; d += 4; e += 5;
        i += 1;
    }
    std::process::exit((a + b + c + d + e) as i32);
}
