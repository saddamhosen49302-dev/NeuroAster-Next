fn main() {
    let mut a: i64 = 0; let mut b: i64 = 1; let mut i: i64 = 0;
    while i < 5_000_000 { let t = a + b; a = b; b = t; i += 1; }
    std::process::exit((a % 10000) as i32);
}
