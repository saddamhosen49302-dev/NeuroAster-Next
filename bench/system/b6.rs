fn main() {
    let mut v = Vec::new();
    for i in 0..10000i64 { v.push([i, 0, 0]); }
    std::process::exit(10000 % 256);
}