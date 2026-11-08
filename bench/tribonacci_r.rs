fn main() {
    let mut a: i64 = 0; let mut b: i64 = 0; let mut c: i64 = 1; let mut i: i64 = 0;
    while i < 1_000_000 { let t = a + b + c; a = b; b = c; c = t; i += 1; }
    std::process::exit((c % 100000) as i32);
}
