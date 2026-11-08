fn main() {
    let mut a: i64 = 0; let mut b: i64 = 1; let mut i: i64 = 0;
    while i < 2_000_000 { let t = 2 * b + a; a = b; b = t; i += 1; }
    std::process::exit((a % 10000) as i32);
}
