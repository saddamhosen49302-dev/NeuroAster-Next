fn main() {
    let mut x: f64 = 1.0;
    let mut i: i64 = 0;
    while i < 5_000_000 {
        x *= 1.0000001;
        if x > 100.0 { x = 1.0; }
        i += 1;
    }
    std::process::exit(0);
}
