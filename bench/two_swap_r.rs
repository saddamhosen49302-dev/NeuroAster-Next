fn main() {
    let mut a: i64 = 1;
    let mut b: i64 = 2;
    let mut i: i64 = 0;
    while i < 5_000_000 {
        let t = a;
        a = b;
        b = t;
        i += 1;
    }
    std::process::exit((a + b) as i32);
}
